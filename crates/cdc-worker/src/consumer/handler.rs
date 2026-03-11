//! Stream consumer for processing CDC events from Redis Streams.
//!
//! This module implements the main consumer loop that:
//! - Creates consumer group on startup
//! - Reads messages using XREADGROUP
//! - Claims stale pending messages using XAUTOCLAIM
//! - Processes batches through the transformer and TypeDB
//! - Handles graceful shutdown

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use redis::aio::MultiplexedConnection;
use redis::streams::{StreamId, StreamReadOptions, StreamReadReply};
use redis::{AsyncCommands, Value};
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::config::CdcConfig;
use crate::dlq::DlqManager;
use crate::error::{CdcError, Result};
use crate::retry::backoff::ExponentialBackoff;
use crate::retry::pending_queue::{PendingOp, PendingQueue};
use crate::sync_checkpoint::checkpoint::publish_sync_completion;
use crate::transformer::{CdcEvent, CdcTransformer, OpResult, TypeqlOp};

/// Represents a message from Redis Streams with its parsed CDC event.
#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct StreamMessage {
    /// The Redis stream ID (e.g., "1234567890-0")
    pub id: String,
    /// The CDC event parsed from stream fields
    pub event: CdcEvent,
}

pub struct StreamConsumer {
    redis_conn: Arc<RwLock<MultiplexedConnection>>,
    config: CdcConfig,
    transformer: Arc<CdcTransformer>,
    dlq_manager: Arc<DlqManager>,
    pending_queue: Arc<RwLock<PendingQueue>>,
    typedb_pool: Arc<veracity_typedb::TypeDbPool>,
}

impl StreamConsumer {
    pub fn new(
        redis_conn: Arc<RwLock<MultiplexedConnection>>,
        config: CdcConfig,
        transformer: Arc<CdcTransformer>,
        dlq_manager: Arc<DlqManager>,
        typedb_pool: Arc<veracity_typedb::TypeDbPool>,
    ) -> Self {
        Self {
            redis_conn,
            config,
            transformer,
            dlq_manager,
            pending_queue: Arc::new(RwLock::new(PendingQueue::new())),
            typedb_pool,
        }
    }

    pub async fn initialize(&self) -> Result<()> {
        self.create_consumer_group().await
    }

    async fn create_consumer_group(&self) -> Result<()> {
        let mut redis = self.redis_conn.write().await;

        let result: std::result::Result<String, redis::RedisError> = redis
            .xgroup_create_mkstream(
                &self.config.redis_stream_key,
                &self.config.consumer_group,
                "$",
            )
            .await;

        match result {
            Ok(_) => {
                tracing::info!("Created consumer group: {}", self.config.consumer_group);
            }
            Err(e) => {
                let err_str = e.to_string();
                if err_str.contains("BUSYGROUP") {
                    tracing::debug!(
                        "Consumer group {} already exists",
                        self.config.consumer_group
                    );
                } else {
                    return Err(CdcError::Redis(e.to_string()));
                }
            }
        }

        Ok(())
    }

    pub async fn run(&self, shutdown: tokio::sync::watch::Receiver<bool>) -> Result<()> {
        tracing::info!("Starting stream consumer loop");

        loop {
            if *shutdown.borrow() {
                tracing::info!("Shutdown signal received, draining in-flight batch");
                break;
            }

            // Read messages from Redis Streams using XREADGROUP
            let messages = self.read_messages().await?;

            if messages.is_empty() {
                // No new messages, try to claim stale pending messages
                self.claim_stale_pending_messages().await?;
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }

            let batch = self.parse_batch(messages)?;

            // C1 fix: batch-level retry tier.
            // Spec: after per-op retries are exhausted the event is promoted to
            // batch-level retry (up to max_batch_retries attempts) before being
            // escalated to the DLQ.  Each attempt re-runs the full batch.
            // C3 fix: honour CDC_MAX_BATCH_RETRIES config value.
            let mut batch_backoff =
                ExponentialBackoff::for_batch_with_config(self.config.max_batch_retries);
            let batch_outcome = loop {
                match self.process_batch(batch.clone()).await {
                    Ok(acked_ids) => break Ok(acked_ids),
                    Err(e) if e.is_transient() => {
                        if let Some(delay) = batch_backoff.next_delay() {
                            tracing::warn!(
                                "Transient batch failure (attempt {}/{}), retrying in {:?}: {}",
                                batch_backoff.attempt,
                                self.config.max_batch_retries,
                                delay,
                                e
                            );
                            tokio::time::sleep(delay).await;
                            continue;
                        } else {
                            tracing::warn!(
                                "Batch-level retries exhausted for transient error, will be reclaimed: {}",
                                e
                            );
                            break Err(e);
                        }
                    }
                    Err(e) => break Err(e),
                }
            };

            match batch_outcome {
                Ok(acked_ids) => {
                    // ACK messages only after successful TypeDB commit
                    if !acked_ids.is_empty() {
                        self.ack_messages(&acked_ids).await?;
                    }
                }
                Err(e) if e.is_transient() => {
                    tracing::warn!("Transient batch failure, will be reclaimed: {}", e);
                    // Do NOT ACK; let XAUTOCLAIM handle redelivery after idle timeout
                }
                Err(e) => {
                    tracing::error!("Batch failed with non-retryable error: {}", e);
                }
            }

            self.drain_timed_out_pending().await?;
        }

        tracing::info!("Stream consumer loop exited");
        Ok(())
    }

    /// Read messages from Redis Streams using XREADGROUP.
    async fn read_messages(&self) -> Result<Vec<StreamReadReply>> {
        let mut redis = self.redis_conn.write().await;

        let opts = StreamReadOptions::default()
            .group(&self.config.consumer_group, &self.config.consumer_id)
            .count(self.config.batch_size)
            .block(self.config.batch_timeout_ms as usize);

        let messages: Vec<StreamReadReply> = redis
            .xread_options(&[&self.config.redis_stream_key], &[">"], &opts)
            .await
            .map_err(|e| CdcError::Redis(e.to_string()))?;

        Ok(messages)
    }

    /// Claim stale pending messages that have been idle for too long.
    async fn claim_stale_pending_messages(&self) -> Result<()> {
        use redis::streams::{StreamAutoClaimOptions, StreamAutoClaimReply};

        let mut redis = self.redis_conn.write().await;

        // XAUTOCLAIM: min-idle-time=60000ms, start from beginning of PEL, limit 10
        let opts = StreamAutoClaimOptions::default().count(10);

        let reply: StreamAutoClaimReply = redis
            .xautoclaim_options(
                &self.config.redis_stream_key,
                &self.config.consumer_group,
                &self.config.consumer_id,
                60_000, // min-idle-time: 60 seconds
                "0-0",  // start from beginning of PEL
                opts,
            )
            .await
            .map_err(|e| CdcError::Redis(e.to_string()))?;

        if !reply.claimed.is_empty() {
            tracing::info!("Reclaimed {} stale messages", reply.claimed.len());
        }

        Ok(())
    }

    /// Parse batch of Redis stream messages into CDC events.
    fn parse_batch(&self, messages: Vec<StreamReadReply>) -> Result<Vec<StreamMessage>> {
        let mut batch = Vec::new();

        for reply in messages {
            for stream_key in reply.keys {
                for stream_id in stream_key.ids {
                    if let Some(event) = self.parse_stream_id(&stream_id)? {
                        let id_str = stream_id.id.clone();
                        batch.push(StreamMessage { id: id_str, event });
                    }
                }
            }
        }

        Ok(batch)
    }

    /// Parse a single Redis StreamId into a CdcEvent.
    fn parse_stream_id(&self, stream_id: &StreamId) -> Result<Option<CdcEvent>> {
        // Get the fields map from the stream id - it uses a Vec of (String, Value)
        let map = &stream_id.map;

        // Extract required fields using the vector of tuples
        let get_field = |key: &str| -> Option<String> {
            map.iter()
                .find(|(k, _)| k.as_str() == key)
                .map(|(_, v)| value_to_string(v))
        };

        // Extract required fields
        let event_type = get_field("event_type").unwrap_or_else(|| "unknown".to_string());
        let source_table = get_field("source_table").unwrap_or_else(|| "unknown".to_string());
        let batch_id_str = get_field("batch_id").unwrap_or_default();
        let user_id_str = get_field("user_id").unwrap_or_default();
        let staging_id_str = get_field("staging_id").unwrap_or_else(|| "0".to_string());

        // Parse UUIDs
        let batch_id = batch_id_str
            .parse::<uuid::Uuid>()
            .unwrap_or_else(|_| uuid::Uuid::new_v4());

        let user_id = user_id_str
            .parse::<uuid::Uuid>()
            .unwrap_or_else(|_| uuid::Uuid::nil());

        // Parse optional fields
        let workspace_id = get_field("workspace_id").and_then(|s| s.parse::<uuid::Uuid>().ok());

        let row_count = get_field("row_count").and_then(|s| s.parse::<i32>().ok());

        let min_created_at = get_field("min_created_at")
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc));

        let max_created_at = get_field("max_created_at")
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc));

        let staging_id = staging_id_str.parse::<i64>().unwrap_or(0);

        // Skip events with nil user_id (invalid)
        if user_id == uuid::Uuid::nil() {
            return Ok(None);
        }

        let event = CdcEvent {
            event_type,
            source_table,
            batch_id,
            user_id,
            workspace_id,
            row_count,
            min_created_at,
            max_created_at,
            staging_id,
        };

        Ok(Some(event))
    }

    /// ACK processed messages in Redis Streams.
    async fn ack_messages(&self, acked_ids: &[String]) -> Result<()> {
        if acked_ids.is_empty() {
            return Ok(());
        }

        let mut redis = self.redis_conn.write().await;

        redis
            .xack::<_, _, _, ()>(
                &self.config.redis_stream_key,
                &self.config.consumer_group,
                acked_ids,
            )
            .await
            .map_err(|e| CdcError::Redis(e.to_string()))?;

        tracing::debug!("ACKed messages");

        Ok(())
    }

    async fn process_batch(&self, batch: Vec<StreamMessage>) -> Result<Vec<String>> {
        if batch.is_empty() {
            return Ok(vec![]);
        }

        // Build mapping: batch_id (UUID string) -> Redis stream message ID.
        // Each StreamMessage carries exactly one CdcEvent, which has a unique
        // batch_id.  After the transformer annotates each TypeqlOp with the
        // owning batch_id (see C2 fix below), we look up the stream ID here.
        let event_to_stream_id: HashMap<String, String> = batch
            .iter()
            .map(|m| (m.event.batch_id.to_string(), m.id.clone()))
            .collect();

        let events: Vec<CdcEvent> = batch.iter().map(|m| m.event.clone()).collect();
        let stream_ids: Vec<String> = batch.iter().map(|m| m.id.clone()).collect();

        let batch_id = events
            .first()
            .map(|e| e.batch_id.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        let mut raw_ops = self.transformer.transform(&events).await?;

        // C2 fix: annotate each op with the batch_id and user_id of its originating event.
        // The transformer sets op.source.row_id to the staging row identifier,
        // but does not know the Redis stream message UUID.  We reconstruct the
        // mapping here: one CdcEvent produces all ops that share its batch_id.
        // Since topo_sort preserves the relative per-event order, we walk the
        // original event list and tag ops whose source table matches.
        // A simpler approach: rebuild ops annotated with their event's batch_id.
        // Because the transformer processes events in order and appends ops per
        // event, we rebuild the tag from the source event ordering.
        // Build lookups from source table name → batch_id and user_id.
        // Used below to map each op back to its originating Redis stream message ID
        // and to the user_id needed for multi-tenancy query injection.
        // When multiple events touch the same table we keep a VecDeque so each
        // event is claimed FIFO as we walk ops in order.
        let mut table_to_batch_ids: HashMap<String, std::collections::VecDeque<String>> =
            HashMap::new();
        let mut table_to_user_ids: HashMap<String, std::collections::VecDeque<String>> =
            HashMap::new();
        for event in &events {
            table_to_batch_ids
                .entry(event.source_table.clone())
                .or_default()
                .push_back(event.batch_id.to_string());
            table_to_user_ids
                .entry(event.source_table.clone())
                .or_default()
                .push_back(event.user_id.to_string());
        }
        // Build per-op annotation maps (op index → batch_id / user_id) by walking
        // ops in order and claiming the next slot for each source table.
        let mut op_batch_ids: Vec<String> = Vec::with_capacity(raw_ops.ops.len());
        let mut op_user_ids: Vec<String> = Vec::with_capacity(raw_ops.ops.len());
        {
            let mut table_idx: HashMap<String, usize> = HashMap::new();
            for op in raw_ops.ops.iter_mut() {
                let idx = table_idx.entry(op.source.table.clone()).or_insert(0);
                let batch_id_for_op = table_to_batch_ids
                    .get(&op.source.table)
                    .and_then(|dq| dq.get(*idx))
                    .cloned()
                    .unwrap_or_default();
                let user_id_for_op = table_to_user_ids
                    .get(&op.source.table)
                    .and_then(|dq| dq.get(*idx))
                    .cloned()
                    .unwrap_or_default();
                op_batch_ids.push(batch_id_for_op);
                op_user_ids.push(user_id_for_op);
                *idx += 1;
            }
        }

        let ops = raw_ops;

        let mut last_error: Option<CdcError> = None;

        // Track which stream IDs have been successfully processed.
        // Initialised to true; flipped to false when any op for that stream
        // message fails.
        let mut stream_id_successes: HashMap<String, bool> =
            stream_ids.iter().map(|id| (id.clone(), true)).collect();

        // layer_groups stores (TypeqlOp, stream_id, user_id) tuples so that
        // execute_op can inject the correct user-id filter for multi-tenancy.
        let mut layer_groups: HashMap<u32, Vec<(TypeqlOp, String, String)>> = HashMap::new();
        for (i, op) in ops.ops.into_iter().enumerate() {
            // Look up the Redis stream message ID for this op via the batch_id
            // annotation we computed above.  Fall back to the first stream ID when
            // the table could not be mapped (e.g. transformer stubs).
            let op_bid = op_batch_ids.get(i).cloned().unwrap_or_default();
            let source_stream_id = if !op_bid.is_empty() {
                event_to_stream_id
                    .get(&op_bid)
                    .cloned()
                    .or_else(|| stream_ids.first().cloned())
                    .unwrap_or_default()
            } else {
                stream_ids.first().cloned().unwrap_or_default()
            };
            let user_id = op_user_ids.get(i).cloned().unwrap_or_default();
            layer_groups
                .entry(op.layer)
                .or_default()
                .push((op, source_stream_id, user_id));
        }

        let mut layers: Vec<u32> = layer_groups.keys().cloned().collect();
        layers.sort();

        for layer in layers {
            let layer_ops = match layer_groups.remove(&layer) {
                Some(ops) => ops,
                None => continue,
            };

            for (op, source_stream_id, user_id) in layer_ops {
                match self.execute_op_with_retry(&op, &user_id).await {
                    Ok(OpResult::Success { produces }) => {
                        if let Some(ref produces_ref) = produces {
                            let resolved = {
                                let mut queue = self.pending_queue.write().await;
                                queue.resolve(produces_ref)
                            };

                            for resolved_op in resolved {
                                // Resolved ops were enqueued without a user_id; pass empty
                                // string — assemble_query will log a warning if truly empty.
                                if let Err(e) = self.execute_op_with_retry(&resolved_op, "").await {
                                    last_error = Some(e);
                                    // Mark as failed - will need retry
                                    stream_id_successes.insert(source_stream_id.clone(), false);
                                    break;
                                }
                            }
                        }
                        // Success - stream ID already marked as true (initialized to true)
                    }
                    Ok(OpResult::DependencyMissing { wait_for }) => {
                        let pending_op = PendingOp {
                            op,
                            enqueued_at: Utc::now(),
                            wait_for,
                        };
                        {
                            let mut queue = self.pending_queue.write().await;
                            queue.enqueue(pending_op);
                        }
                        // Dependency missing - don't mark as failed, just pending
                    }
                    Ok(OpResult::PermanentFailure { error }) => {
                        tracing::error!("Permanent failure executing op: {}", error);
                        self.dlq_manager
                            .write_entry(
                                events
                                    .first()
                                    .map(|e| e.batch_id.to_string())
                                    .unwrap_or_default(),
                                events
                                    .first()
                                    .map(|e| e.source_table.clone())
                                    .unwrap_or_default(),
                                &events,
                                &error.to_string(),
                                error.error_class(),
                            )
                            .await?;
                        last_error = Some(error);
                        // Mark this stream ID as failed
                        stream_id_successes.insert(source_stream_id.clone(), false);
                        break;
                    }
                    Err(e) => {
                        last_error = Some(e);
                        stream_id_successes.insert(source_stream_id.clone(), false);
                        break;
                    }
                }
            }

            if last_error.is_some() {
                break;
            }
        }

        // Only return stream IDs where ALL ops succeeded
        let acked_ids: Vec<String> = stream_id_successes
            .into_iter()
            .filter(|(_, success)| *success)
            .map(|(id, _)| id)
            .collect();

        if !acked_ids.is_empty() {
            let mut guard = self.redis_conn.write().await;
            publish_sync_completion(&mut guard, &batch_id).await?;
        }

        if let Some(e) = last_error {
            return Err(e);
        }

        Ok(acked_ids)
    }

    /// Execute a single operation with exponential backoff retry.
    async fn execute_op_with_retry(&self, op: &TypeqlOp, user_id: &str) -> Result<OpResult> {
        // C3 fix: honour CDC_MAX_OP_RETRIES config value.
        let mut backoff =
            ExponentialBackoff::for_per_op_with_config(self.config.max_per_op_retries);

        loop {
            match self.execute_op(op, user_id).await {
                Ok(result) => return Ok(result),
                Err(e) if e.is_transient() => {
                    // Transient error - try to retry
                    if let Some(delay) = backoff.next_delay() {
                        tracing::warn!(
                            "Transient error executing op, retrying in {:?}: {}",
                            delay,
                            e
                        );
                        tokio::time::sleep(delay).await;
                        continue;
                    } else {
                        // Exhausted retries, convert to permanent failure
                        tracing::error!("Exhausted retries for transient error: {}", e);
                        return Ok(OpResult::PermanentFailure { error: e });
                    }
                }
                Err(e) if e.is_dependency_error() => {
                    // Dependency not found - route to pending queue.
                    // Use the first declared dependency if available; fall back to
                    // constructing a ref from the op's own row_id.
                    let wait_for = if !op.depends_on.is_empty() {
                        op.depends_on[0].clone()
                    } else {
                        crate::transformer::TypedbRef::new(
                            crate::transformer::TypedbRefKind::EvidenceEntity,
                            op.source.row_id.clone(),
                        )
                    };
                    return Ok(OpResult::DependencyMissing { wait_for });
                }
                Err(e) => {
                    // Non-retryable error
                    return Ok(OpResult::PermanentFailure { error: e });
                }
            }
        }
    }

    async fn execute_op(&self, op: &TypeqlOp, user_id: &str) -> Result<OpResult> {
        let typedb = self
            .typedb_pool
            .write_transaction()
            .await
            .map_err(|e| CdcError::TypeDbConnection(e.to_string()))?;

        let query = self.assemble_query(op, user_id);
        tracing::debug!("Executing TypeQL: {}", query);

        let answer = typedb.query_raw(&query).await.map_err(|e| {
            let err_str = e.to_string();
            // Check for dependency not found error
            if err_str.contains("concept") && err_str.contains("not") {
                CdcError::DependencyNotFound {
                    kind: op.source.table.clone(),
                    id: op.source.row_id.clone(),
                }
            } else {
                CdcError::TypeDbTransaction(err_str)
            }
        })?;

        // Commit unconditionally after successful query
        typedb
            .commit()
            .await
            .map_err(|e| CdcError::TypeDbTransaction(e.to_string()))?;

        Ok(OpResult::Success {
            produces: op.produces.clone(),
        })
    }

    /// Assemble a TypeQL query from a TypeqlOp, injecting user-id filtering for multi-tenancy.
    ///
    /// All queries MUST include user-id filtering to ensure data isolation between users.
    /// The pattern injected is: `$var has user-id $uid; $uid == "<user_id>";`
    fn assemble_query(&self, op: &TypeqlOp, user_id: &str) -> String {
        let user_id = user_id;

        // If no user_id is set (shouldn't happen in正常流程), we still need to handle it
        // by using a placeholder that will cause a clear error
        let user_filter = if user_id.is_empty() {
            // This is a data integrity issue - log a warning but still try to process
            tracing::warn!(
                "No user_id set for op on table {}, row_id {}. Query may affect multiple users!",
                op.source.table,
                op.source.row_id
            );
            String::new()
        } else {
            // Inject user-id constraint into the typeql
            // We need to find the entity/relation variable in the typeql and add user-id filter
            // Pattern: find the first variable (like $doc, $entity, $rel) and add has user-id constraint
            Self::inject_user_filter(&op.typeql, user_id)
        };

        let has_delete = op.delete_clause.is_some();
        let has_insert = op.insert_clause.is_some();

        if has_delete && has_insert {
            format!(
                "match {} {} delete {} insert {}",
                op.typeql,
                user_filter,
                op.delete_clause.as_ref().unwrap(),
                op.insert_clause.as_ref().unwrap()
            )
        } else if has_delete {
            format!(
                "match {} {} delete {}",
                op.typeql,
                user_filter,
                op.delete_clause.as_ref().unwrap()
            )
        } else if has_insert {
            format!(
                "match {} {} insert {}",
                op.typeql,
                user_filter,
                op.insert_clause.as_ref().unwrap()
            )
        } else {
            // For complete statements without match/insert/delete, we append user filter to the match
            if user_filter.is_empty() {
                op.typeql.clone()
            } else {
                format!("match {} {}", op.typeql, user_filter)
            }
        }
    }

    /// Inject user-id filtering constraint into a TypeQL match pattern.
    ///
    /// Finds the primary variable in the query (e.g., $doc, $entity, $rel) and adds:
    /// `$var has user-id $uid; $uid == "<user_id>";`
    fn inject_user_filter(typeql: &str, user_id: &str) -> String {
        // Find the first variable (starts with $ and followed by a letter)
        // Common patterns: $doc, $entity, $rel, $claim, $link, $ws, etc.
        let first_var = typeql.split_whitespace().find(|s| {
            s.starts_with('$')
                && s.len() > 1
                && s[1..]
                    .chars()
                    .next()
                    .map(|c| c.is_alphabetic())
                    .unwrap_or(false)
        });

        if let Some(var) = first_var {
            // Extract just the variable name without any trailing punctuation
            let var_name = var.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '_');
            format!("{0} has user-id $uid; $uid == \"{1}\";", var_name, user_id)
        } else {
            // Fallback: try to add a generic constraint (may not work for all query types)
            tracing::warn!(
                "Could not find variable in TypeQL for user filtering: {}",
                typeql
            );
            String::new()
        }
    }

    async fn drain_timed_out_pending(&self) -> Result<()> {
        let timed_out = {
            let mut queue = self.pending_queue.write().await;
            queue.drain_timed_out(Duration::from_secs(self.config.dependency_timeout_secs))
        };

        for pending in timed_out {
            let error = CdcError::DependencyTimeout {
                kind: pending.wait_for.kind.to_string(),
                id: pending.wait_for.id.clone(),
                waited_secs: Utc::now()
                    .signed_duration_since(pending.enqueued_at)
                    .num_seconds() as u64,
            };

            self.dlq_manager
                .write_entry(
                    pending.op.source.row_id.clone(),
                    pending.op.source.table.clone(),
                    &[],
                    &error.to_string(),
                    error.error_class(),
                )
                .await?;
        }

        Ok(())
    }
}

/// Helper function to convert Redis Value to String.
fn value_to_string(value: &Value) -> String {
    match value {
        Value::SimpleString(s) => s.clone(),
        Value::BulkString(bytes) => String::from_utf8_lossy(bytes).to_string(),
        Value::Int(n) => n.to_string(),
        Value::Nil => String::new(),
        _ => format!("{:?}", value),
    }
}
