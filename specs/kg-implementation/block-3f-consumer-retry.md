# Block 3f: Consumer, Retry, DLQ & Backfill (consumer/, retry/, dlq/, backfill/)

## Overview

Implement the Redis Streams consumer loop, exponential backoff retry, dependency pending queue, PostgreSQL-backed dead letter queue, and the backfill scanner for initial sync and disaster recovery. This is the execution layer that reads CDC events from Redis, runs them through the transformer, commits to TypeDB, and handles all failure modes.

Depends on Block 3c (transformer core types) and Block 3a (config, error types).

## References

- Parent spec: `specs/kg-implementation/block-3-cdc-pipeline.md` (Components 7, 15-18, 19-20)
- Redis Streams API: `redis` crate 0.27.x — `XREADGROUP`, `XACK`, `XAUTOCLAIM`, `XGROUP CREATE`

## Files to Create

```
crates/cdc-worker/src/
├── consumer/
│   ├── mod.rs
│   └── handler.rs
├── retry/
│   ├── mod.rs
│   ├── backoff.rs
│   └── pending_queue.rs
├── dlq/
│   ├── mod.rs
│   └── postgres_dlq.rs
├── backfill/
│   ├── mod.rs
│   └── scanner.rs
├── health/
│   ├── mod.rs
│   └── monitor.rs
└── sync_checkpoint/
    ├── mod.rs
    └── checkpoint.rs
```

## Implementation Details

### 1. `consumer/handler.rs` — Stream Consumer

**Consumer group setup** (run once on startup):
```rust
// Create consumer group if it doesn't exist (MKSTREAM creates the stream key if absent)
redis.xgroup_create_mkstream(
    &config.redis_stream_key,
    &config.consumer_group,
    "$",  // start from latest (new events only; backfill covers historical)
).await
// BUSYGROUP error is expected and should be ignored (group already exists)
```

**Main XREADGROUP loop:**
```rust
loop {
    let messages = redis.xreadgroup(
        &config.consumer_group,
        &config.consumer_id,
        &[(&config.redis_stream_key, ">")],  // ">" = new messages only
        Some(config.batch_size),              // default 100
        Some(config.batch_timeout_ms),        // default 5000ms
    ).await?;

    if messages.is_empty() {
        claim_stale_pending_messages(&mut redis, &config).await?;
        continue;
    }

    let batch = parse_batch(messages)?;
    match process_batch(batch, &transformer, &typedb_pool, &dlq).await {
        Ok(acked_ids) => {
            redis.xack(&config.redis_stream_key, &config.consumer_group, &acked_ids).await?;
        }
        Err(e) if e.is_transient() => {
            // Do not ACK; let XAUTOCLAIM handle redelivery after idle timeout
            tracing::warn!("Transient batch failure, will be reclaimed: {}", e);
        }
        Err(e) => {
            // Non-retryable at batch level; individual ops were already DLQ'd
            tracing::error!("Batch failed with non-retryable error: {}", e);
        }
    }
}
```

**Stale pending message recovery** (XAUTOCLAIM):
```rust
async fn claim_stale_pending_messages(redis: &mut Connection, config: &CdcConfig) -> Result<()> {
    let (_, claimed, _) = redis.xautoclaim(
        &config.redis_stream_key,
        &config.consumer_group,
        &config.consumer_id,
        60_000,  // min-idle-time: 60 seconds
        "0-0",   // start from beginning of PEL
        Some(10), // max messages to claim at once
    ).await?;
    if !claimed.is_empty() {
        tracing::info!("Reclaimed {} stale messages", claimed.len());
    }
    Ok(())
}
```

> **CRITICAL: TypeqlOp Execution Pattern**
>
> The handler routes `TypeqlOp` based on which clauses are `Some()`:
>
> | `delete_clause` | `insert_clause` | TypeQL assembled |
> |-----------------|-----------------|------------------|
> | `None` | `None` | `{typeql}` (complete statement) |
> | `None` | `Some(ins)` | `match {typeql}; insert {ins};` |
> | `Some(del)` | `None` | `match {typeql}; delete {del};` |
> | `Some(del)` | `Some(ins)` | `match {typeql}; delete {del}; insert {ins};` |
>
> The handler NEVER searches for or splits on the word "delete" in the query string.

**Batch processing flow:**
1. Transform all events in the batch via `CdcTransformer::transform()`
2. Run topological sort on the resulting ops
3. Execute ops layer by layer against TypeDB
4. For each successful op with `produces`, call `pending_queue.resolve(produced_ref)` and re-queue resolved ops
5. For `DependencyNotFound` errors, enqueue in `PendingQueue`
6. For permanent errors, write to DLQ
7. Periodically call `pending_queue.drain_timed_out()` and DLQ timed-out ops

**Graceful shutdown** (SIGTERM in main.rs):
```rust
tokio::select! {
    _ = shutdown_signal() => {
        tracing::info!("SIGTERM received, draining in-flight batch (max 30s)");
        // Stop accepting new messages; finish current batch; ACK processed; exit
    }
    result = consumer_loop.run() => { ... }
}
```

### 2. `retry/backoff.rs` — Exponential Backoff

```rust
pub struct ExponentialBackoff {
    pub attempt: u32,
    pub base_delay_ms: u64,   // 1000
    pub max_delay_ms: u64,    // 300_000 (5 min)
    pub max_attempts: u32,    // 3 for per-op; 5 for batch-level
}

impl ExponentialBackoff {
    pub fn next_delay(&mut self) -> Option<Duration> {
        if self.attempt >= self.max_attempts {
            return None;  // Exhausted; caller should DLQ the event
        }
        let delay = self.base_delay_ms * (2u64.pow(self.attempt));
        let capped = delay.min(self.max_delay_ms);
        self.attempt += 1;
        Some(Duration::from_millis(capped))
    }
}
```

Retry schedule: 1s, 2s, 4s, 8s... capped at 5min. After `max_attempts`: promote to DLQ.

- Per-op retries: `max_attempts = 3` (`CDC_MAX_OP_RETRIES`)
- Batch-level retries: `max_attempts = 5` (`CDC_MAX_BATCH_RETRIES`)

### 3. `retry/pending_queue.rs` — Dependency Queue

```rust
pub struct PendingQueue {
    inner: HashMap<String, Vec<PendingOp>>,
}

pub struct PendingOp {
    pub op: TypeqlOp,
    pub enqueued_at: DateTime<Utc>,
    pub wait_for: TypedbRef,
}

impl PendingQueue {
    pub fn enqueue(&mut self, op: TypeqlOp, wait_for: TypedbRef);
    pub fn resolve(&mut self, ref_: &TypedbRef) -> Vec<TypeqlOp>;
    pub fn drain_timed_out(&mut self, timeout: Duration) -> Vec<PendingOp>;
}
```

- `enqueue()`: Stores an op indexed by `"{kind}:{id}"` key (e.g., `"entity-id:abc123"`)
- `resolve()`: Called after each successful TypeDB sync. Returns all ops waiting on the given ref.
- `drain_timed_out()`: Returns ops waiting longer than `CDC_DEPENDENCY_TIMEOUT_SECS` (default 3600). These go to DLQ with `error_class = 'dependency_timeout'`.

### 4. `dlq/postgres_dlq.rs` — Dead Letter Queue

```rust
pub struct PostgresDlq {
    pool: sqlx::PgPool,
}

pub struct DlqEntry {
    pub event_id: String,
    pub event_type: String,
    pub source_table: String,
    pub payload: serde_json::Value,
    pub error_message: String,
    pub error_class: String,
    pub stack_trace: Option<String>,
    pub retry_count: i32,
    pub consumer_id: String,
}

impl PostgresDlq {
    pub async fn write(&self, entry: DlqEntry) -> Result<()>;
    pub async fn depth(&self) -> Result<i64>;  // COUNT(*) WHERE resolved = FALSE
    pub async fn list_unresolved(&self, page: i64, per_page: i64) -> Result<Vec<DlqRow>>;
    pub async fn mark_resolved(&self, id: i64, note: &str) -> Result<()>;
}
```

DLQ writes go to `cdc_dead_letter_queue` table (created in Block 3b migration).

`data_integrity` errors (missing user_id) trigger an immediate alert via webhook in addition to the DLQ entry.

### 5. `backfill/scanner.rs` — Backfill Scanner

```rust
pub struct BackfillScanner {
    pg_pool: sqlx::PgPool,
    redis_publisher: StagingPublisher,
    config: CdcConfig,
}

impl BackfillScanner {
    pub async fn scan_table(&self, table: &str, last_cursor: DateTime<Utc>) -> Result<DateTime<Utc>>;
    pub async fn run_full_backfill(&self) -> Result<()>;
}
```

**Table scan order** (must follow insertion dependency order):
1. `workspaces`
2. `articles`
3. `extracted_entities`
4. `claims`
5. `entity_links`
6. `evidence_lifecycle_events`

**Cursor query pattern:**
```sql
SELECT id, user_id, <...columns...>, created_at
FROM <table>
WHERE created_at > $1
ORDER BY created_at ASC
LIMIT $2  -- backfill_batch_size (default 500)
```

After each batch, persist cursor:
```sql
INSERT INTO cdc_sync_cursors (table_name, last_cursor)
VALUES ($1, $2)
ON CONFLICT (table_name) DO UPDATE SET last_cursor = $2, updated_at = NOW()
```

**Triggered by:**
- `CDC_BACKFILL_ENABLED=true` at startup
- Manual admin endpoint `POST /internal/cdc/backfill/start`
- Automatic trigger if TypeDB entity count is 0 and PG has rows

All backfill inserts are idempotent (re-scanning produces no net effect due to `not { ... }` guards).

### 6. `sync_checkpoint/checkpoint.rs` — waitForSync Primitive

After a batch is fully committed to TypeDB:

```rust
pub async fn publish_sync_completion(redis: &mut Connection, batch_id: &str) -> Result<()> {
    // Set a Redis key with 1 hour TTL
    redis.set_ex(format!("veracity:cdc:sync:{}", batch_id), "completed", 3600).await?;

    // Append to the ordered checkpoints stream
    redis.xadd("veracity:cdc:sync-checkpoints", "*", &[
        ("batch_id", batch_id),
        ("status", "completed"),
        ("completed_at", &chrono::Utc::now().to_rfc3339()),
    ]).await?;

    Ok(())
}
```

### 7. `health/monitor.rs` — Health Monitor

Axum HTTP server on `CDC_HEALTH_PORT` (default 9090). Routes: `GET /health` (JSON with `healthy`, `sync_lag_seconds`, `stream_depth`, `dead_letter_depth`), `GET /metrics` (Prometheus), `GET /internal/cdc/dead-letter` (paginated), `POST /internal/cdc/dead-letter/:id/reprocess`, `POST /internal/cdc/dead-letter/:id/discard`, `GET /internal/cdc/dead-letter/stats`, `POST /internal/cdc/backfill/start`.

**Prometheus metrics** (8 total): `cdc_sync_lag_seconds` (Gauge), `cdc_stream_depth` (Gauge), `cdc_events_processed_total` (Counter, labels: table/action), `cdc_events_failed_total` (Counter, labels: table/error_class), `cdc_batch_duration_seconds` (Histogram), `cdc_typeql_operations_total` (Counter), `cdc_dead_letter_depth` (Gauge), `cdc_consumer_pending` (Gauge).

**Alerts** (POST to `CDC_ALERT_WEBHOOK_URL` if set): sync lag >60s=warning, >300s=critical; DLQ depth >100=warning, >1000=critical; consumer stalled (idle>120s + pending>100)=warning; any `data_integrity` DLQ entry=critical; consumer loop stopped=critical.

## Acceptance Criteria

- [ ] Consumer creates consumer group with `XGROUP CREATE ... MKSTREAM` on startup (BUSYGROUP ignored)
- [ ] Consumer uses XREADGROUP with batch_size=100 and block timeout=5000ms
- [ ] Consumer calls XAUTOCLAIM for stale pending messages (idle > 60s)
- [ ] Consumer ACKs messages only after successful TypeDB write transaction commit
- [ ] Consumer does NOT ACK on transient errors (allows redelivery)
- [ ] Consumer handles SIGTERM gracefully: drains in-flight batch (max 30s), then exits
- [ ] TypeqlOp execution uses clause-based assembly (never string-splits on "delete")
- [ ] Transient errors retry with 1s / 2s / 4s backoff, up to 3 attempts per op
- [ ] After 3 per-op retries, event is promoted to batch-level retry (up to 5 attempts)
- [ ] After batch retries exhausted, event is written to `cdc_dead_letter_queue`
- [ ] `DependencyNotFound` errors go to pending queue (not DLQ)
- [ ] Pending ops older than 1 hour are DLQ'd with `dependency_timeout`
- [ ] DLQ entries include full payload as JSONB, error_class, consumer_id, retry_count
- [ ] `data_integrity` errors trigger immediate alert
- [ ] `CDC_BACKFILL_ENABLED=true` starts full-table backfill on startup
- [ ] Backfill processes tables in dependency order
- [ ] Backfill uses cursor-based pagination, persists cursor to `cdc_sync_cursors`
- [ ] All backfill inserts are idempotent
- [ ] After TypeDB commit, sync checkpoint key is SET with 1-hour TTL
- [ ] `GET /health` returns JSON health status
- [ ] `GET /metrics` returns Prometheus metrics
- [ ] Unit test: `ExponentialBackoff::next_delay()` returns None after `max_attempts`
- [ ] Unit test: `PendingQueue::resolve()` returns blocked ops when prerequisite is provided
- [ ] Integration test (marked `#[ignore]`): full pipeline — insert PG row, verify TypeDB entity created
