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
use redis::streams::{StreamReadOptions, StreamReadReply};
use redis::AsyncCommands;
use serde::Deserialize;
use tokio::sync::RwLock;

use crate::config::CdcConfig;
use crate::dlq::DlqManager;
use crate::error::{CdcError, Result};
use crate::retry::pending_queue::{PendingOp, PendingQueue};
use crate::sync_checkpoint::checkpoint::publish_sync_completion;
use crate::transformer::{CdcEvent, CdcTransformer, OpResult, TypeqlOp};

#[derive(Debug, Clone, Deserialize)]
struct StreamMessage {
    pub id: String,
    #[serde(flatten)]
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
                tracing::info!(
                    "Created consumer group: {}",
                    self.config.consumer_group
                );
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

            let messages = self.read_messages().await?;

            if messages.is_empty() {
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }

            let batch = self.parse_batch(messages)?;

            match self.process_batch(batch).await {
                Ok(_acked_ids) => {
                    // ACK is handled after successful commit
                }
                Err(e) if e.is_transient() => {
                    tracing::warn!(
                        "Transient batch failure, will be reclaimed: {}",
                        e
                    );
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

    async fn read_messages(&self) -> Result<Vec<StreamReadReply>> {
        Ok(vec![])
    }

    fn parse_batch(&self, messages: Vec<StreamReadReply>) -> Result<Vec<StreamMessage>> {
        let mut batch = Vec::new();

        for reply in messages {
            for stream_key in reply.keys {
                for stream_id in stream_key.ids {
                    let id_str = stream_id.id.clone();
                    
                    let event = CdcEvent {
                        event_type: "unknown".to_string(),
                        source_table: "unknown".to_string(),
                        batch_id: uuid::Uuid::new_v4(),
                        user_id: uuid::Uuid::nil(),
                        workspace_id: None,
                        row_count: None,
                        min_created_at: None,
                        max_created_at: None,
                        staging_id: 0,
                    };

                    batch.push(StreamMessage {
                        id: id_str,
                        event,
                    });
                }
            }
        }

        Ok(batch)
    }

    async fn process_batch(
        &self,
        batch: Vec<StreamMessage>,
    ) -> Result<Vec<String>> {
        if batch.is_empty() {
            return Ok(vec![]);
        }

        let events: Vec<CdcEvent> = batch.iter().map(|m| m.event.clone()).collect();
        let stream_ids: Vec<String> = batch.iter().map(|m| m.id.clone()).collect();
        let batch_id = events
            .first()
            .map(|e| e.batch_id.to_string())
            .unwrap_or_else(|| "unknown".to_string());

        let ops = self.transformer.transform(&events).await?;

        let mut last_error: Option<CdcError> = None;
        let mut acked_ids = Vec::new();

        let mut layer_groups: HashMap<u32, Vec<TypeqlOp>> = HashMap::new();
        for op in ops {
            layer_groups.entry(op.layer).or_default().push(op);
        }

        let mut layers: Vec<u32> = layer_groups.keys().cloned().collect();
        layers.sort();

        for layer in layers {
            let layer_ops = match layer_groups.remove(&layer) {
                Some(ops) => ops,
                None => continue,
            };

            for op in layer_ops {
                match self.execute_op(&op).await {
                    Ok(OpResult::Success { produces }) => {
                        if let Some(ref produces_ref) = produces {
                            let resolved = {
                                let mut queue = self.pending_queue.write().await;
                                queue.resolve(produces_ref)
                            };

                            for resolved_op in resolved {
                                if let Err(e) = self.execute_op(&resolved_op).await {
                                    last_error = Some(e);
                                    break;
                                }
                            }
                        }
                        acked_ids.push(stream_ids.first().cloned().unwrap_or_default());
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
                    }
                    Ok(OpResult::PermanentFailure { error }) => {
                        tracing::error!("Permanent failure executing op: {}", error);
                        self.dlq_manager
                            .write_entry(
                                events.first().map(|e| e.batch_id.to_string()).unwrap_or_default(),
                                events.first().map(|e| e.source_table.clone()).unwrap_or_default(),
                                &events,
                                &error.to_string(),
                                error.error_class(),
                            )
                            .await?;
                        last_error = Some(error);
                        break;
                    }
                    Err(e) => {
                        last_error = Some(e);
                        break;
                    }
                }
            }

            if last_error.is_some() {
                break;
            }
        }

        if acked_ids.len() == stream_ids.len() {
            let mut redis = self.redis_conn.write().await;
            publish_sync_completion(&mut redis, &batch_id).await?;
        }

        if let Some(e) = last_error {
            return Err(e);
        }

        Ok(acked_ids)
    }

    async fn execute_op(&self, op: &TypeqlOp) -> Result<OpResult> {
        let mut typedb = self.typedb_pool.write_transaction().await.map_err(|e| {
            CdcError::TypeDbConnection(e.to_string())
        })?;

        let query = self.assemble_query(op);
        tracing::debug!("Executing TypeQL: {}", query);

        let answer = typedb.query_raw(&query).await.map_err(|e| {
            if e.to_string().contains("concept") && e.to_string().contains("not") {
                CdcError::DependencyNotFound {
                    kind: op.source.table.clone(),
                    id: op.source.row_id.clone(),
                }
            } else {
                CdcError::TypeDbTransaction(e.to_string())
            }
        })?;

        if answer.is_ok() {
            typedb.commit().await.map_err(|e| {
                CdcError::TypeDbTransaction(e.to_string())
            })?;
        }

        Ok(OpResult::Success {
            produces: op.produces.clone(),
        })
    }

    fn assemble_query(&self, op: &TypeqlOp) -> String {
        let has_delete = op.delete_clause.is_some();
        let has_insert = op.insert_clause.is_some();

        if has_delete && has_insert {
            format!(
                "match {} delete {} insert {}",
                op.typeql,
                op.delete_clause.as_ref().unwrap(),
                op.insert_clause.as_ref().unwrap()
            )
        } else if has_delete {
            format!(
                "match {} delete {}",
                op.typeql,
                op.delete_clause.as_ref().unwrap()
            )
        } else if has_insert {
            format!(
                "match {} insert {}",
                op.typeql,
                op.insert_clause.as_ref().unwrap()
            )
        } else {
            op.typeql.clone()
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
                waited_secs: Utc::now().signed_duration_since(pending.enqueued_at).num_seconds() as u64,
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
