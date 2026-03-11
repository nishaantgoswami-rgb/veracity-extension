# Block 3: CDC Pipeline (`crates/cdc-worker`)

## Overview

Create a new binary crate `crates/cdc-worker` that implements the full Change Data Capture pipeline: PostgreSQL → Redis Streams → TypeDB. This is the bridge that makes the knowledge graph live. After the extraction service writes entities, claims, and relations to PostgreSQL, this pipeline syncs them into TypeDB where inference rules activate and structural analysis becomes queryable. A bug in this path means extracted evidence never reaches the graph.

The pipeline has five major components: a PG staging table (replaces LISTEN/NOTIFY for durability), a staging publisher that polls and publishes to Redis Streams, a CDC consumer that reads the stream and writes to TypeDB, a transformer that maps PG rows to TypeQL operations with topological ordering, and a backfill scanner for initial sync and disaster recovery.

## References

- Primary design doc: `docs/design/cdc-pipeline.md` — the authoritative source; read in full before implementing
- PostgreSQL schema: `crates/core/src/storage/postgres/schema.sql` — existing tables (articles, claims, workspaces)
- TypeDB schema: `schemas/typedb/veracity-schema.tql` — entity/relation types and attribute ownership
- Block 1 spec: `specs/kg-implementation/block-1-typedb-client.md` — `veracity-typedb` crate (required dependency)
- ADR-0008: `docs/0008-knowledge-graph-typedb.md` — knowledge graph architecture decisions
- ADR-0009: Research engine pipeline, Phase 3→4 boundary and sync requirements
- Redis Streams: `redis` crate 0.27.x (`XADD`, `XREADGROUP`, `XACK`, `XAUTOCLAIM`, `XLEN`, `XPENDING`)

## Files to Create

### New crate structure

```
crates/cdc-worker/
├── Cargo.toml
└── src/
    ├── main.rs                  — Binary entry point; wires components, handles SIGTERM
    ├── config.rs                — All config from env vars
    ├── error.rs                 — CdcError enum with all error variants
    │
    ├── staging/
    │   ├── mod.rs
    │   └── publisher.rs         — Polls cdc_staging_events; publishes to Redis Streams
    │
    ├── consumer/
    │   ├── mod.rs
    │   └── handler.rs           — XREADGROUP loop; dispatches batches to transformer
    │
    ├── transformer/
    │   ├── mod.rs               — CdcTransformer: PG row → Vec<TypeqlOp>
    │   ├── articles.rs          — articles → source-document
    │   ├── entities.rs          — extracted_entities → evidence-entity subtypes
    │   ├── claims.rs            — claims → claim + claim-source + claim-about
    │   ├── entity_links.rs      — entity_links → extracted-link + provenance
    │   ├── workspaces.rs        — workspaces → workspace anchor node
    │   ├── lifecycle.rs         — evidence_lifecycle_events → negation/retraction/etc.
    │   ├── deletes.rs           — soft delete, hard delete, GDPR account purge
    │   └── topo_sort.rs         — Kahn's algorithm topological sort for insert ordering
    │
    ├── retry/
    │   ├── mod.rs
    │   ├── backoff.rs           — Exponential backoff: 1s, 2s, 4s, 8s, cap 5min
    │   └── pending_queue.rs     — Dependency queue for unresolved entity references
    │
    ├── dlq/
    │   ├── mod.rs
    │   └── postgres_dlq.rs      — Write to cdc_dead_letter_queue (PostgreSQL-backed)
    │
    ├── backfill/
    │   ├── mod.rs
    │   └── scanner.rs           — Cursor-based full-table scan for initial sync / recovery
    │
    ├── health/
    │   ├── mod.rs
    │   └── monitor.rs           — Health endpoint, Prometheus metrics, alert webhooks
    │
    └── sync_checkpoint/
        ├── mod.rs
        └── checkpoint.rs        — waitForSync: SET veracity:cdc:sync:<batch_id> in Redis
```

### New PostgreSQL migration

The following SQL should be added as a new migration file (not inline in schema.sql):

```
crates/core/src/storage/postgres/migrations/
└── 0002_cdc_tables.sql
```

### New TypeDB schema additions

No TypeDB schema changes are required. The transformer maps to types already defined in `schemas/typedb/veracity-schema.tql`.

## Files to Modify

- `Cargo.toml` (workspace root) — Add `crates/cdc-worker` to workspace members
- `crates/core/src/storage/postgres/schema.sql` — Add the new CDC/extraction tables (see SQL DDL section below)

## Implementation Details

---

### Component 1: PostgreSQL Schema Additions

Add these tables to `crates/core/src/storage/postgres/schema.sql` (or migration `0002_cdc_tables.sql`). These are the tables CDC consumes from and manages internally.

#### `extracted_entities` — structured entity records from NER/LLM extraction

```sql
CREATE TABLE IF NOT EXISTS extracted_entities (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID        NOT NULL,
    workspace_id     UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    batch_id         UUID        NOT NULL,
    name             TEXT        NOT NULL,
    aliases          JSONB       NOT NULL DEFAULT '[]',
    description      TEXT,
    entity_type      TEXT        NOT NULL,  -- 'person','organization','location','event','concept', or free-form
    lifecycle_state  TEXT        NOT NULL DEFAULT 'active',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_extracted_entities_user_id    ON extracted_entities(user_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_batch_id   ON extracted_entities(batch_id);
CREATE INDEX IF NOT EXISTS idx_extracted_entities_entity_type ON extracted_entities(entity_type);
```

#### `entity_links` — structured entity relationships from extraction

```sql
CREATE TABLE IF NOT EXISTS entity_links (
    id                 UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id            UUID        NOT NULL,
    workspace_id       UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    batch_id           UUID        NOT NULL,
    subject_entity_id  UUID        NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    object_entity_id   UUID        NOT NULL REFERENCES extracted_entities(id) ON DELETE CASCADE,
    link_type          TEXT        NOT NULL,
    article_id         UUID        REFERENCES articles(id) ON DELETE SET NULL,
    source_location    TEXT,
    extraction_method  TEXT        NOT NULL DEFAULT 'llm',
    confidence         REAL        NOT NULL DEFAULT 0.5,
    extracted_at       TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    lifecycle_state    TEXT        NOT NULL DEFAULT 'active',
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_entity_links_user_id           ON entity_links(user_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_batch_id          ON entity_links(batch_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_subject_entity_id ON entity_links(subject_entity_id);
CREATE INDEX IF NOT EXISTS idx_entity_links_object_entity_id  ON entity_links(object_entity_id);
```

#### `evidence_lifecycle_events` — explicit transition records

```sql
CREATE TABLE IF NOT EXISTS evidence_lifecycle_events (
    id               UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id          UUID        NOT NULL,
    transition_type  TEXT        NOT NULL,   -- 'negated','retracted','superseded','fabricated','recontextualized'
    target_entity_id UUID,                   -- entity being transitioned (if evidence-entity)
    target_claim_id  UUID,                   -- claim being transitioned (if claim)
    target_link_id   UUID,                   -- link being transitioned (if entity-link)
    actor_entity_id  UUID,                   -- entity performing the transition (negating, retracting, etc.)
    transition_reason TEXT,
    transitioned_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_lifecycle_events_user_id           ON evidence_lifecycle_events(user_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_target_entity_id  ON evidence_lifecycle_events(target_entity_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_target_claim_id   ON evidence_lifecycle_events(target_claim_id);
CREATE INDEX IF NOT EXISTS idx_lifecycle_events_transition_type   ON evidence_lifecycle_events(transition_type);
```

#### `cdc_staging_events` — durable trigger bridge (replaces LISTEN/NOTIFY)

```sql
CREATE TABLE IF NOT EXISTS cdc_staging_events (
    id             BIGSERIAL   PRIMARY KEY,
    event_type     TEXT        NOT NULL,   -- 'extraction_batch_ready','article_inserted','workspace_created',
                                           --  'entity_soft_deleted','entity_hard_deleted','user_account_deleted'
    source_table   TEXT        NOT NULL,   -- 'articles','extracted_entities','claims','entity_links',
                                           --  'workspaces','evidence_lifecycle_events'
    batch_id       UUID        NOT NULL,
    user_id        UUID        NOT NULL,
    workspace_id   UUID,
    row_count      INTEGER,
    min_created_at TIMESTAMPTZ,
    max_created_at TIMESTAMPTZ,
    published      BOOLEAN     NOT NULL DEFAULT FALSE,  -- set TRUE after Redis XADD
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Partial index: only unpublished rows need polling
CREATE INDEX IF NOT EXISTS cdc_staging_events_unpublished
    ON cdc_staging_events (id)
    WHERE published = FALSE;
```

#### `cdc_dead_letter_queue` — PostgreSQL-backed DLQ (O-04: not Redis)

```sql
CREATE TABLE IF NOT EXISTS cdc_dead_letter_queue (
    id              BIGSERIAL   PRIMARY KEY,
    event_id        TEXT        NOT NULL,   -- original Redis Streams message ID (e.g. "1234567890123-0")
    event_type      TEXT        NOT NULL,
    source_table    TEXT        NOT NULL,
    payload         JSONB       NOT NULL,   -- full original CDC event payload
    error_message   TEXT        NOT NULL,
    error_class     TEXT        NOT NULL,   -- 'transient','transformation','schema_violation',
                                           --  'dependency_timeout','data_integrity'
    stack_trace     TEXT,
    retry_count     INTEGER     NOT NULL DEFAULT 0,
    first_failed_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_failed_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    consumer_id     TEXT        NOT NULL,
    resolved        BOOLEAN     NOT NULL DEFAULT FALSE,
    resolved_at     TIMESTAMPTZ,
    resolution_note TEXT
);

CREATE INDEX IF NOT EXISTS cdc_dlq_unresolved
    ON cdc_dead_letter_queue (first_failed_at)
    WHERE resolved = FALSE;
CREATE INDEX IF NOT EXISTS cdc_dlq_event_type
    ON cdc_dead_letter_queue (event_type, resolved);
```

#### `cdc_delete_log` — captures entity IDs before row deletion

Required because DELETE triggers fire after the row is gone; the CDC worker needs the entity ID to issue TypeDB delete queries.

```sql
CREATE TABLE IF NOT EXISTS cdc_delete_log (
    id           BIGSERIAL   PRIMARY KEY,
    entity_id    UUID        NOT NULL,
    entity_type  TEXT        NOT NULL,   -- 'extracted_entities','claims','entity_links'
    user_id      UUID        NOT NULL,
    deleted_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    hard_delete  BOOLEAN     NOT NULL DEFAULT FALSE,
    processed    BOOLEAN     NOT NULL DEFAULT FALSE,
    processed_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_cdc_delete_log_unprocessed
    ON cdc_delete_log (deleted_at)
    WHERE processed = FALSE;
CREATE INDEX IF NOT EXISTS idx_cdc_delete_log_entity_id
    ON cdc_delete_log (entity_id);
```

#### `cdc_sync_cursors` — backfill cursor state for disaster recovery

```sql
CREATE TABLE IF NOT EXISTS cdc_sync_cursors (
    table_name   TEXT        PRIMARY KEY,
    last_cursor  TIMESTAMPTZ NOT NULL,    -- last created_at value processed by the backfill scanner
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

---

### Component 2: PostgreSQL Trigger Functions

These triggers fire in the same transaction as source-table writes, writing a row to `cdc_staging_events` before the transaction commits. This is what makes events durable — even if the staging publisher crashes, the rows remain for recovery.

#### Trigger for INSERT events (articles, extracted_entities, claims, entity_links, workspaces)

```sql
-- Trigger function for single-row INSERT events (articles, workspaces)
CREATE OR REPLACE FUNCTION cdc_notify_insert() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        TG_TABLE_NAME || '_inserted',
        TG_TABLE_NAME,
        gen_random_uuid(),
        NEW.user_id,
        NEW.workspace_id,  -- NULL for articles; present for extracted_entities
        1,
        NEW.created_at,
        NEW.created_at
    );
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

-- Attach to articles
CREATE TRIGGER cdc_articles_insert
    AFTER INSERT ON articles
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_insert();

-- Attach to workspaces
CREATE TRIGGER cdc_workspaces_insert
    AFTER INSERT ON workspaces
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_insert();
```

#### Trigger for batch INSERT events (extracted_entities, claims, entity_links)

Batch-aware: uses the `batch_id` column to aggregate the staging event count. The trigger fires per-row but the ON CONFLICT updates the aggregate. Use `INSERT ... ON CONFLICT` to avoid one staging row per entity:

```sql
-- Batch-aggregate trigger function (requires batch_id column on source table)
CREATE OR REPLACE FUNCTION cdc_notify_batch_insert() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    )
    SELECT
        'extraction_batch_ready',
        TG_TABLE_NAME,
        NEW.batch_id,
        NEW.user_id,
        NEW.workspace_id,
        COUNT(*),
        MIN(created_at),
        MAX(created_at)
    FROM (
        SELECT user_id, workspace_id, created_at
        FROM extracted_entities WHERE batch_id = NEW.batch_id
        UNION ALL
        SELECT user_id, workspace_id, created_at
        FROM entity_links WHERE batch_id = NEW.batch_id
    ) combined
    ON CONFLICT DO NOTHING;  -- deduplicates within batch; staging publisher handles the rest
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
```

**Implementation note:** The per-row aggregate trigger is complex. A simpler alternative: the extraction service explicitly calls `INSERT INTO cdc_staging_events(...)` once after completing a batch write, rather than relying on per-row triggers. Both approaches are valid; the explicit post-batch insert is more predictable. Use whichever the implementing agent finds cleaner, but document the choice.

#### Trigger for DELETE events

```sql
CREATE OR REPLACE FUNCTION cdc_notify_delete() RETURNS TRIGGER AS $$
BEGIN
    -- Log the entity ID before the row disappears
    INSERT INTO cdc_delete_log (entity_id, entity_type, user_id, hard_delete)
    VALUES (
        OLD.id,
        TG_TABLE_NAME,
        OLD.user_id,
        COALESCE(OLD.lifecycle_state, '') != 'deleted'  -- hard delete if not already soft-deleted
    );

    -- Queue the CDC event
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        CASE
            WHEN COALESCE(OLD.lifecycle_state, '') = 'deleted' THEN 'entity_soft_deleted'
            ELSE 'entity_hard_deleted'
        END,
        TG_TABLE_NAME,
        gen_random_uuid(),
        OLD.user_id,
        OLD.workspace_id,
        1,
        OLD.created_at,
        OLD.created_at
    );
    RETURN OLD;
END;
$$ LANGUAGE plpgsql;

-- Attach to extraction tables
CREATE TRIGGER cdc_extracted_entities_delete
    AFTER DELETE ON extracted_entities
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_delete();

CREATE TRIGGER cdc_claims_delete
    AFTER DELETE ON claims
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_delete();

CREATE TRIGGER cdc_entity_links_delete
    AFTER DELETE ON entity_links
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_delete();
```

#### Trigger for evidence_lifecycle_events

```sql
CREATE OR REPLACE FUNCTION cdc_notify_lifecycle() RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO cdc_staging_events (
        event_type, source_table, batch_id, user_id, workspace_id,
        row_count, min_created_at, max_created_at
    ) VALUES (
        'lifecycle_transition',
        'evidence_lifecycle_events',
        gen_random_uuid(),
        NEW.user_id,
        NULL,
        1,
        NEW.created_at,
        NEW.created_at
    );
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER cdc_lifecycle_events_insert
    AFTER INSERT ON evidence_lifecycle_events
    FOR EACH ROW EXECUTE FUNCTION cdc_notify_lifecycle();
```

---

### Component 3: `Cargo.toml`

```toml
[package]
name = "cdc-worker"
version.workspace = true
edition.workspace = true
license.workspace = true

[[bin]]
name = "cdc-worker"
path = "src/main.rs"

[dependencies]
veracity-typedb = { path = "../typedb" }  # Block 1

# Async runtime
tokio = { workspace = true }

# Redis Streams
redis = { version = "0.27", features = ["tokio-comp", "streams", "aio"] }

# PostgreSQL
sqlx = { version = "0.8", features = ["runtime-tokio-native-tls", "postgres", "uuid", "chrono", "json"] }

# Serialization
serde = { workspace = true }
serde_json = { workspace = true }

# Error handling
thiserror = { workspace = true }
anyhow = { workspace = true }

# Utilities
chrono = { workspace = true }
uuid = { workspace = true }
tracing = { workspace = true }
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }
async-trait = { workspace = true }

# Graceful shutdown
tokio-util = { version = "0.7", features = ["rt"] }

# HTTP health endpoint
axum = { version = "0.7", features = ["json"] }

# Prometheus metrics
prometheus = "0.13"
```

---

### Component 4: `config.rs`

All configuration is loaded from environment variables. No defaults should be assumed for secrets.

```rust
pub struct CdcConfig {
    // PostgreSQL
    pub database_url: String,           // DATABASE_URL (required)

    // Redis
    pub redis_url: String,              // REDIS_URL (required)

    // TypeDB — matches Block 1 config
    pub typedb_host: String,            // TYPEDB_HOST (required)
    pub typedb_port: u16,               // TYPEDB_PORT (default: 1729)
    pub typedb_database: String,        // TYPEDB_DATABASE (default: "veracity")

    // Staging publisher
    pub poll_interval_ms: u64,          // CDC_POLL_INTERVAL_MS (default: 100)

    // Consumer group
    pub consumer_group: String,         // CDC_CONSUMER_GROUP (default: "typedb-sync")
    pub consumer_id: String,            // CDC_CONSUMER_ID (default: hostname + PID)
    pub redis_stream_key: String,       // CDC_STREAM_KEY (default: "veracity:cdc:events")
    pub batch_size: usize,              // CDC_BATCH_SIZE (default: 100)
    pub batch_timeout_ms: u64,          // CDC_BATCH_TIMEOUT_MS (default: 5000)

    // Retry
    pub max_per_op_retries: u32,        // CDC_MAX_OP_RETRIES (default: 3)
    pub max_batch_retries: u32,         // CDC_MAX_BATCH_RETRIES (default: 5)
    pub dependency_timeout_secs: u64,   // CDC_DEPENDENCY_TIMEOUT_SECS (default: 3600)

    // Health endpoint
    pub health_port: u16,               // CDC_HEALTH_PORT (default: 9090)

    // Alerting
    pub alert_webhook_url: Option<String>,  // CDC_ALERT_WEBHOOK_URL (optional)
    pub lag_warn_secs: u64,             // CDC_LAG_WARN_SECS (default: 60)
    pub lag_critical_secs: u64,         // CDC_LAG_CRITICAL_SECS (default: 300)
    pub dlq_warn_depth: u64,            // CDC_DLQ_WARN_DEPTH (default: 100)
    pub dlq_critical_depth: u64,        // CDC_DLQ_CRITICAL_DEPTH (default: 1000)

    // Backfill
    pub backfill_enabled: bool,         // CDC_BACKFILL_ENABLED (default: false)
    pub backfill_batch_size: usize,     // CDC_BACKFILL_BATCH_SIZE (default: 500)
}
```

Load using `std::env::var` with explicit error messages. Do NOT use dotenv in this crate — env vars come from the deployment environment.

---

### Component 5: `error.rs`

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CdcError {
    // Transient — eligible for exponential backoff retry
    #[error("TypeDB connection failed: {0}")]
    TypeDbConnection(String),

    #[error("TypeDB transaction failed: {0}")]
    TypeDbTransaction(String),

    #[error("Redis error: {0}")]
    Redis(#[from] redis::RedisError),

    #[error("PostgreSQL error: {0}")]
    Postgres(#[from] sqlx::Error),

    #[error("Network timeout: {0}")]
    Timeout(String),

    // Semantic — dependency not yet available in TypeDB
    #[error("Dependency not found in TypeDB: {kind} id={id}")]
    DependencyNotFound { kind: String, id: String },

    #[error("Dependency wait timeout: {kind} id={id} waited={waited_secs}s")]
    DependencyTimeout { kind: String, id: String, waited_secs: u64 },

    // Transformation — permanent failure, goes to DLQ
    #[error("Transformation failed for {table} id={id}: {reason}")]
    Transformation { table: String, id: String, reason: String },

    #[error("Missing required field {field} in {table} row id={id}")]
    MissingField { table: String, id: String, field: String },

    // TypeDB schema rejection — permanent, goes to DLQ
    #[error("TypeDB rejected query (schema violation): {0}")]
    SchemaViolation(String),

    // Data integrity — permanent, alert immediately
    #[error("Missing user-id on CDC event from {source_table} batch={batch_id}")]
    MissingUserId { source_table: String, batch_id: String },

    // Configuration
    #[error("Missing required env var: {0}")]
    Config(String),
}

impl CdcError {
    /// Whether this error should be retried with exponential backoff.
    pub fn is_transient(&self) -> bool {
        matches!(self,
            CdcError::TypeDbConnection(_) |
            CdcError::TypeDbTransaction(_) |
            CdcError::Redis(_) |
            CdcError::Postgres(_) |
            CdcError::Timeout(_)
        )
    }

    /// Whether this error indicates a missing prerequisite (should go to pending queue).
    pub fn is_dependency_error(&self) -> bool {
        matches!(self, CdcError::DependencyNotFound { .. })
    }

    /// Error class string for DLQ storage.
    pub fn error_class(&self) -> &'static str {
        match self {
            CdcError::TypeDbConnection(_) | CdcError::TypeDbTransaction(_) |
            CdcError::Redis(_) | CdcError::Postgres(_) | CdcError::Timeout(_) => "transient",
            CdcError::DependencyNotFound { .. } => "dependency",
            CdcError::DependencyTimeout { .. } => "dependency_timeout",
            CdcError::Transformation { .. } | CdcError::MissingField { .. } => "transformation",
            CdcError::SchemaViolation(_) => "schema_violation",
            CdcError::MissingUserId { .. } => "data_integrity",
            CdcError::Config(_) => "config",
        }
    }
}

pub type Result<T> = std::result::Result<T, CdcError>;
```

---

### Component 6: `staging/publisher.rs` — Staging Publisher

Polls `cdc_staging_events` on a 100ms interval, publishes unpublished rows to Redis Streams, marks them published. This is the durable bridge between PG triggers and the Redis stream.

**Key behaviors:**
- Queries `SELECT ... WHERE published = FALSE ORDER BY id LIMIT 100` in a loop
- For each row, calls `XADD veracity:cdc:events * field1 val1 field2 val2 ...` using the Redis Streams API
- After a successful XADD, executes `UPDATE cdc_staging_events SET published = TRUE WHERE id = $1`
- The UPDATE must happen immediately after the XADD (not batched) to prevent duplicate publishes on crash
- If XADD fails, logs the error and retries on the next poll cycle — the row stays unpublished
- Uses advisory lock `pg_try_advisory_lock(42)` to prevent multiple publisher instances from racing (only one publisher should run at a time; others stand by)

**Redis event payload schema** (XADD field-value pairs):

| Field | Source | Notes |
|---|---|---|
| `event_type` | `cdc_staging_events.event_type` | |
| `source_table` | `cdc_staging_events.source_table` | |
| `batch_id` | `cdc_staging_events.batch_id` | UUID as string |
| `user_id` | `cdc_staging_events.user_id` | UUID as string; MUST be present |
| `workspace_id` | `cdc_staging_events.workspace_id` | May be empty string if NULL |
| `row_count` | `cdc_staging_events.row_count` | Integer as string |
| `min_created_at` | `cdc_staging_events.min_created_at` | ISO 8601 |
| `max_created_at` | `cdc_staging_events.max_created_at` | ISO 8601 |
| `staging_id` | `cdc_staging_events.id` | BIGSERIAL; useful for debugging |

**CRITICAL**: Assert `user_id` is non-empty before publishing. If `user_id` is NULL or empty, write a `data_integrity` DLQ entry and skip the row. Do not publish user-less events to the stream.

---

### Component 7: `consumer/handler.rs` — Stream Consumer

Reads from Redis Streams using consumer groups for at-least-once delivery. Dispatches batches to the transformer.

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
    // Read up to batch_size messages, block for batch_timeout_ms
    let messages = redis.xreadgroup(
        &config.consumer_group,
        &config.consumer_id,
        &[(&config.redis_stream_key, ">")],  // ">" = new messages not delivered to this group
        Some(config.batch_size),
        Some(config.batch_timeout_ms),
    ).await?;

    if messages.is_empty() {
        // No new messages; also check for stale pending messages via XAUTOCLAIM
        claim_stale_pending_messages(&mut redis, &config).await?;
        continue;
    }

    // Process the batch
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

**Stale pending message recovery** (`XAUTOCLAIM`):

```rust
async fn claim_stale_pending_messages(redis: &mut Connection, config: &CdcConfig) -> Result<()> {
    // Claim messages idle for > 60 seconds (may be from a crashed consumer)
    let (_, claimed, _) = redis.xautoclaim(
        &config.redis_stream_key,
        &config.consumer_group,
        &config.consumer_id,
        60_000,  // min-idle-time: 60 seconds
        "0-0",   // start from beginning of PEL
        Some(10), // max messages to claim at once
    ).await?;
    // Process claimed messages normally
    if !claimed.is_empty() {
        tracing::info!("Reclaimed {} stale messages", claimed.len());
    }
    Ok(())
}
```

**Graceful shutdown** (SIGTERM handling in `main.rs`):

```rust
tokio::select! {
    _ = shutdown_signal() => {
        tracing::info!("SIGTERM received, draining in-flight batch (max 30s)");
        // Stop accepting new messages; finish current batch; ACK processed; exit
    }
    result = consumer_loop.run() => { ... }
}
```

---

### Component 8: `transformer/mod.rs` — The Core Transformer

The transformer takes a CDC event + raw PG rows and produces an ordered `Vec<TypeqlOp>` ready for execution. This is the most complex module.

#### Core types

> **CRITICAL: TypeqlOp Clause Separation**
>
> The `TypeqlOp` struct stores **match, delete, and insert clauses separately** — NOT as a monolithic TypeQL string. The consumer/handler assembles them into valid TypeQL at execution time. This prevents substring-split bugs (e.g., splitting on the word "delete" when it appears in attribute values).

```rust
/// A single TypeQL operation to be executed against TypeDB.
/// Operations are ordered by the topological sort before execution.
#[derive(Debug, Clone)]
pub struct TypeqlOp {
    /// The match clause (without "match" keyword). Used for all operation types.
    pub typeql: String,
    /// Optional delete clause. If Some, the handler emits: match {typeql}; delete {delete_clause};
    /// If None and insert_clause is None, the handler treats typeql as a complete statement.
    pub delete_clause: Option<String>,
    /// Optional insert clause. If Some (and delete is None): match {typeql}; insert {insert_clause};
    /// If both delete and insert are Some: match-delete-insert (update pattern).
    pub insert_clause: Option<String>,
    /// Dependency kind and ID that must exist in TypeDB before this op can run.
    /// None = no dependency (entity inserts, for example).
    pub depends_on: Option<TypedbRef>,
    /// What this op produces in TypeDB (so dependents can be scheduled after it).
    pub produces: Option<TypedbRef>,
    /// The table and row ID that generated this op (for DLQ attribution).
    pub source: OpSource,
    /// Topological layer. Set by topo_sort; 0 = no deps, higher = depends on lower.
    pub layer: u32,
    /// DELETE operations have reversed dependency order.
    pub is_delete: bool,
}

/// A reference to a TypeDB entity or relation by its key attribute.
#[derive(Debug, Clone)]
pub struct TypedbRef {
    pub kind: TypedbRefKind,
    pub id: String,  // UUID as string
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypedbRefKind {
    SourceDocument,  // document-id
    EvidenceEntity,  // entity-id
    Claim,           // claim-id
    EntityLink,      // link-id
    Workspace,       // workspace-id
}

#[derive(Debug, Clone)]
pub struct OpSource {
    pub table: String,
    pub row_id: String,
}
```

#### Topological sort layers

The sort resolves these layers in order for INSERT operations (reversed for DELETE):

| Layer | Types | Reason |
|---|---|---|
| 0 | `source-document`, `evidence-entity` subtypes, `workspace`, `claim` | No TypeDB dependencies |
| 1 | `claim-source` | Requires `claim` (layer 0) + `source-document` (layer 0) |
| 1 | `entity-link` (extracted-link) | Requires two `evidence-entity` (layer 0) |
| 2 | `claim-about` | Requires `claim` (layer 0) + `evidence-entity` (layer 0) — may be deferred |
| 2 | `provenance` | Requires `entity-link` (layer 1) + `source-document` (layer 0) |
| 3 | Lifecycle relations (`negation`, `retraction`, etc.) | Requires existing entities (layer 0) |

For DELETE operations, reverse the layer order: relations before entities (layer 2→1→0).

See `topo_sort.rs` for the Kahn's algorithm implementation. Reference: Yantra project `src/storage/sync/TypeQLTransformer.topologicalSort()` (C11 in the design doc).

---

### Component 9: `transformer/articles.rs` — Article → source-document

**Trigger:** `event_type = 'articles_inserted'`

**PG query:**
```sql
SELECT id, user_id, url, title, author, published_at, fetched_at, source_feed, created_at
FROM articles
WHERE id = $1
```

**TypeQL output** (idempotent insert using `not { ... }` guard):

> **CRITICAL: Guard on `entity-id` (the @key), NOT `document-id`**. The TypeDB schema declares `entity-id` as `@key` on `evidence-entity` (parent of `source-document`). The idempotency guard must match on `entity-id` to prevent @key constraint violations. `document-id` is a secondary attribute, not the identity key.

```typeql
match
  not { $doc isa source-document, has entity-id "<article_id>"; };
insert
  $doc isa source-document,
    has entity-id "<article_id>",
    has document-id "<article_id>",
    has user-id "<user_id>",
    has url "<url>",
    has title "<title>",
    has author "<author>",            -- only if NOT NULL
    has published-at <published_at>,  -- only if NOT NULL; TypeDB datetime literal
    has ingested-at <fetched_at>,
    has publisher "<source_feed>",    -- only if NOT NULL
    has document-type "article",
    has lifecycle-state "active",
    has created-at <created_at>;
```

**NULL handling:** For nullable columns (`author`, `published_at`, `source_feed`), emit the attribute line only if the value is not NULL. TypeDB will reject `has author ""` as meaningless — omit the attribute entirely.

**Datetime format:** TypeDB datetime literals use ISO 8601 without timezone: `2026-03-11T09:00:00`. Strip timezone, convert to UTC before inserting.

---

### Component 10: `transformer/entities.rs` — extracted_entities → evidence-entity subtypes

**Trigger:** `event_type = 'extraction_batch_ready'` with `source_table = 'extracted_entities'`

**PG query:**
```sql
SELECT id, user_id, workspace_id, name, aliases, description, entity_type, lifecycle_state, created_at
FROM extracted_entities
WHERE batch_id = $1
ORDER BY created_at ASC
```

**Entity type mapping:**

| `entity_type` value | TypeDB type | Notes |
|---|---|---|
| `person` | `person` | |
| `organization`, `org` | `organization` | |
| `location`, `geo_location`, `place` | `geo-location` | |
| `event` | `event` | |
| `concept`, `idea`, `topic` | `concept` | |
| anything else | `extracted-entity` | Add `has entity-type "<entity_type>"` |

**TypeQL output** (person example):

```typeql
match
  not { $e isa evidence-entity, has entity-id "<entity_id>"; };
insert
  $e isa person,
    has user-id "<user_id>",
    has entity-id "<entity_id>",
    has name "<name>",
    has alias "<alias_0>",      -- one line per alias from JSON array
    has alias "<alias_1>",
    has description "<description>",  -- only if NOT NULL
    has lifecycle-state "active",
    has created-at <created_at>;
```

**Layer:** 0 (no TypeDB dependencies)

---

### Component 11: `transformer/claims.rs` — claims → claim + claim-source + claim-about

**Trigger:** `event_type = 'extraction_batch_ready'` with `source_table = 'claims'`

> **CRITICAL: Claims Table Schema**
>
> The `claims` table does NOT have `user_id` or `batch_id` columns. Claims are article-scoped:
> - The `batch_id` from the CDC event is the **article_id**, not a claims batch
> - The user context is resolved by joining with the `articles` table
> - Do NOT query `c.user_id` or `c.batch_id` — these columns do not exist

**PG query:**
```sql
SELECT c.id, c.subject, c.predicate, c.object, c.claim_date,
       c.is_hearsay, c.confidence_score, c.article_id, c.created_at,
       a.user_id,  -- user context from articles table
       -- Try to resolve subject to an extracted entity
       ee.id AS resolved_entity_id
FROM claims c
JOIN articles a ON a.id = c.article_id
LEFT JOIN extracted_entities ee
    ON ee.name = c.subject AND ee.user_id = a.user_id
WHERE c.article_id = $1  -- batch_id from event = article_id
```

**Produces three TypeqlOp entries per claim:**

Op 1 — Insert claim entity (layer 0):
```typeql
match
  not { $c isa claim, has claim-id "<claim_id>"; };
insert
  $c isa claim,
    has user-id "<user_id>",
    has claim-id "<claim_id>",
    has claim-text "<predicate> <object>",
    has claim-type "<'hearsay' if is_hearsay else 'direct'>",
    has lifecycle-state "active",
    has extracted-at <created_at>,
    has created-at <created_at>;
```

Op 2 — claim-source relation (layer 1, depends on: claim + source-document):
```typeql
match
  $c isa claim, has claim-id "<claim_id>";
  $doc isa source-document, has document-id "<article_id>";
insert
  (asserted-claim: $c, source-doc: $doc) isa claim-source,
    has source-location "extracted",
    has extraction-method "llm",
    has extracted-at <created_at>,
    has user-id "<user_id>";
```

Op 3 — claim-about relation (layer 2, depends on: claim + evidence-entity; may be deferred):
```typeql
match
  $c isa claim, has claim-id "<claim_id>";
  $e isa evidence-entity, has entity-id "<resolved_entity_id>";
  not { (asserting-claim: $c, about-entity: $e) isa claim-about; };
insert
  (asserting-claim: $c, about-entity: $e) isa claim-about,
    has user-id "<user_id>";
```

**Deferred resolution:** If `resolved_entity_id` is NULL (subject didn't match a known entity), Op 3 is placed in the `PendingQueue` with key `entity_name:<subject>`. When new entities are synced, the pending queue is scanned for name matches and deferred ops are re-queued.

---

### Component 12: `transformer/entity_links.rs` — entity_links → extracted-link + provenance

**Trigger:** `event_type = 'extraction_batch_ready'` with `source_table = 'entity_links'`

**PG query:**
```sql
SELECT id, user_id, subject_entity_id, object_entity_id, link_type,
       article_id, source_location, extraction_method, confidence, extracted_at,
       lifecycle_state, created_at
FROM entity_links
WHERE batch_id = $1
ORDER BY created_at ASC
```

**Note on TypeDB entity-link subtypes:** The TypeDB schema defines typed subtypes (`affiliation`, `funding`, `participation`, `location-link`, `authorship`, `ownership`, `communication`) and a catch-all `extracted-link`. Map `link_type` values to subtypes where possible:

| `link_type` value | TypeDB type |
|---|---|
| `affiliation`, `member_of`, `employed_by` | `affiliation` |
| `funding`, `funds`, `sponsor` | `funding` |
| `participation`, `participated_in` | `participation` |
| `location`, `located_in`, `based_in` | `location-link` |
| `authored`, `wrote`, `published` | `authorship` |
| `owns`, `ownership` | `ownership` |
| `communicated_with`, `spoke_to` | `communication` |
| anything else | `extracted-link` (with `has link-type "<link_type>"`) |

**Produces two TypeqlOp entries per link:**

Op 1 — Insert entity-link (layer 1, depends on: subject entity + object entity):
```typeql
match
  $subj isa evidence-entity, has entity-id "<subject_entity_id>";
  $obj isa evidence-entity, has entity-id "<object_entity_id>";
  not { $l isa entity-link, has link-id "<link_id>"; };
insert
  $l (subject: $subj, object: $obj) isa extracted-link,  -- or typed subtype
    has link-id "<link_id>",
    has link-type "<link_type>",   -- only for extracted-link; omit for typed subtypes
    has user-id "<user_id>",
    has lifecycle-state "active",
    has created-at <created_at>;
```

Op 2 — Insert provenance hyper-relation (layer 2, depends on: entity-link + source-document):
```typeql
match
  $l isa entity-link, has link-id "<link_id>";
  $doc isa source-document, has document-id "<article_id>";
insert
  (evidenced-claim: $l, source: $doc) isa provenance,
    has source-location "<source_location>",
    has extraction-method "<extraction_method>",
    has extracted-at <extracted_at>,
    has confidence <confidence>,
    has user-id "<user_id>";
```

**Dependency error:** If the `MATCH` for subject or object entity returns zero results, the operation raises `CdcError::DependencyNotFound`. It is placed in the `PendingQueue` and retried when those entity IDs are successfully synced.

---

### Component 13: `transformer/lifecycle.rs` — evidence_lifecycle_events → TypeDB relations

**Trigger:** `event_type = 'lifecycle_transition'`

**PG query:**
```sql
SELECT id, user_id, transition_type, target_entity_id, target_claim_id, target_link_id,
       actor_entity_id, transition_reason, transitioned_at
FROM evidence_lifecycle_events
WHERE id = $1
```

**TypeQL patterns by `transition_type`:**

`negated`:
```typeql
match
  $actor isa evidence-entity, has entity-id "<actor_entity_id>";
  $target isa evidence-entity, has entity-id "<target_entity_id>";
insert
  (negating-evidence: $actor, negated-evidence: $target) isa negation,
    has transitioned-at <transitioned_at>,
    has transition-reason "<transition_reason>",
    has user-id "<user_id>";

# Update lifecycle-state on the negated entity
match
  $e isa evidence-entity, has entity-id "<target_entity_id>", has lifecycle-state $s;
delete
  $e has lifecycle-state $s;
insert
  $e has lifecycle-state "negated";
```

`retracted` (retracting-source is the source-document):
```typeql
match
  $src isa source-document, has document-id "<actor_entity_id>";  -- actor is source-document
  $target isa evidence-entity, has entity-id "<target_entity_id>";
insert
  (retracting-source: $src, retracted-evidence: $target) isa retraction,
    has transitioned-at <transitioned_at>,
    has transition-reason "<transition_reason>",
    has user-id "<user_id>";
```

`superseded`, `fabricated`, `recontextualized` follow the same pattern with their respective relation types (`supersession`, `fabrication-marker`, `recontextualization`) and roles from the schema.

**Lifecycle events bypass batching** — they are processed immediately as single-operation transactions. Do not buffer them in the batch accumulator.

---

### Component 14: `transformer/deletes.rs` — DELETE propagation

#### Soft delete

```typeql
match
  $e isa evidence-entity, has entity-id "<entity_id>", has lifecycle-state $s;
delete
  $e has lifecycle-state $s;
insert
  $e has lifecycle-state "deleted";
```

Works for claims (using `claim-id`) and entity-links (using `link-id`) as well.

#### Hard delete (cascade)

```typeql
# Step 1: Delete all relations where this entity plays a role
match
  $e isa evidence-entity, has entity-id "<entity_id>";
  $rel ($e) isa relation;
delete
  $rel isa relation;

# Step 2: Delete the entity itself
match
  $e isa evidence-entity, has entity-id "<entity_id>";
delete
  $e isa evidence-entity;
```

These two ops run in separate TypeDB write transactions, in order.

The CDC worker reads the entity ID and type from `cdc_delete_log` (not the now-deleted source table row).

#### GDPR account purge

```typeql
# Step 1: Delete all relations owned by this user
match
  $rel isa relation, has user-id "<user_id>";
delete
  $rel isa relation;

# Step 2: Delete all entities owned by this user
match
  $e isa entity, has user-id "<user_id>";
delete
  $e isa entity;
```

After each step, issue a verification count query. The purge is retried if the count is non-zero. Write a row to `user_purge_log` (a simple table: `user_id, initiated_at, completed_at, verified`) on success.

---

### Component 15: `retry/backoff.rs` — Exponential Backoff

```rust
pub struct ExponentialBackoff {
    pub attempt: u32,
    pub base_delay_ms: u64,   // 1000
    pub max_delay_ms: u64,    // 300_000 (5 min)
    pub max_attempts: u32,    // 3 for per-op; 5 for batch-level
}

impl ExponentialBackoff {
    /// Returns the delay for the current attempt, then increments attempt counter.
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

Retry schedule:
- Attempt 0: 1s
- Attempt 1: 2s
- Attempt 2: 4s
- Attempt 3: 8s
- After `max_attempts`: promote to DLQ

---

### Component 16: `retry/pending_queue.rs` — Dependency Queue

Stores `TypeqlOp` items that failed with `DependencyNotFound`, indexed by the missing prerequisite ID.

```rust
pub struct PendingQueue {
    // Map from prerequisite TypeDB key (e.g. "entity-id:abc123") to list of blocked ops
    inner: HashMap<String, Vec<PendingOp>>,
}

pub struct PendingOp {
    pub op: TypeqlOp,
    pub enqueued_at: DateTime<Utc>,
    pub wait_for: TypedbRef,   // the missing prerequisite
}

impl PendingQueue {
    /// Enqueue an op that is waiting for a prerequisite.
    pub fn enqueue(&mut self, op: TypeqlOp, wait_for: TypedbRef);

    /// Called after successfully syncing a TypeDB entity.
    /// Returns all ops that were waiting on this entity.
    pub fn resolve(&mut self, ref_: &TypedbRef) -> Vec<TypeqlOp>;

    /// Find and return all ops that have been waiting longer than the timeout.
    /// These should be DLQ'd with error_class = 'dependency_timeout'.
    pub fn drain_timed_out(&mut self, timeout: Duration) -> Vec<PendingOp>;
}
```

After each successful batch commit to TypeDB, call `pending_queue.resolve(produced_ref)` for each `TypeqlOp::produces` value in the batch, and re-queue the resolved ops for immediate processing.

---

### Component 17: `dlq/postgres_dlq.rs` — Dead Letter Queue

```rust
pub struct PostgresDlq {
    pool: sqlx::PgPool,
}

pub struct DlqEntry {
    pub event_id: String,      // Redis Streams message ID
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

    pub async fn list_unresolved(
        &self,
        page: i64,
        per_page: i64,
    ) -> Result<Vec<DlqRow>>;

    pub async fn mark_resolved(&self, id: i64, note: &str) -> Result<()>;
}
```

---

### Component 18: `backfill/scanner.rs` — Backfill Scanner (Phase A per O-02)

The backfill scanner reads every row from source tables and publishes them through the same transformer pipeline. This serves two purposes: initial sync of existing PG data into TypeDB, and disaster recovery after a TypeDB restore or schema migration.

**Cursor-based approach:**

```rust
pub struct BackfillScanner {
    pg_pool: sqlx::PgPool,
    redis_publisher: StagingPublisher,
    config: CdcConfig,
}

impl BackfillScanner {
    /// Scan a single table from the last cursor position.
    /// Returns the new cursor position (last processed created_at).
    pub async fn scan_table(
        &self,
        table: &str,
        last_cursor: DateTime<Utc>,
    ) -> Result<DateTime<Utc>>;

    /// Run the full backfill: scan all source tables in topological order.
    /// Persists cursor to cdc_sync_cursors after each batch.
    pub async fn run_full_backfill(&self) -> Result<()>;
}
```

**Table scan order** (must follow insertion dependency order):

1. `workspaces` — workspace anchor nodes (no dependencies)
2. `articles` — source-documents (no dependencies)
3. `extracted_entities` — evidence entities (no dependencies)
4. `claims` — claims (depends on articles)
5. `entity_links` — links (depends on extracted_entities)
6. `evidence_lifecycle_events` — lifecycle transitions (depends on entities)

**Cursor query pattern:**

```sql
SELECT id, user_id, <...columns...>, created_at
FROM <table>
WHERE created_at > $1          -- last cursor
ORDER BY created_at ASC
LIMIT $2                       -- backfill_batch_size (default 500)
```

After each batch, update `cdc_sync_cursors`:

```sql
INSERT INTO cdc_sync_cursors (table_name, last_cursor)
VALUES ($1, $2)
ON CONFLICT (table_name) DO UPDATE SET last_cursor = $2, updated_at = NOW()
```

**Backfill is triggered by:**
- `CDC_BACKFILL_ENABLED=true` at startup (initial sync)
- Manual admin endpoint `POST /internal/cdc/backfill/start` with optional `table` and `since` params
- Automatic trigger if TypeDB health check detects entity count is 0 and PG has rows

---

### Component 19: `sync_checkpoint/checkpoint.rs` — waitForSync Primitive

After a batch is fully committed to TypeDB, the sync handler writes a completion signal:

```rust
pub async fn publish_sync_completion(
    redis: &mut Connection,
    batch_id: &str,
) -> Result<()> {
    // Set a Redis key with 1 hour TTL
    redis.set_ex(
        format!("veracity:cdc:sync:{}", batch_id),
        "completed",
        3600,
    ).await?;

    // Also append to the ordered checkpoints stream
    redis.xadd(
        "veracity:cdc:sync-checkpoints",
        "*",
        &[
            ("batch_id", batch_id),
            ("status", "completed"),
            ("completed_at", &chrono::Utc::now().to_rfc3339()),
        ],
    ).await?;

    Ok(())
}
```

The API layer (`crates/api`) will implement the `GET /api/cdc/sync-status?batch_id=<uuid>` SSE endpoint using `GET veracity:cdc:sync:<batch_id>` to poll for completion. That endpoint is out of scope for this block but depends on the key schema defined here.

---

### Component 20: `health/monitor.rs` — Health Monitor

Exposes an HTTP endpoint on `CDC_HEALTH_PORT` (default 9090) with the following routes:

| Route | Response |
|---|---|
| `GET /health` | JSON health status (see design doc §9) |
| `GET /metrics` | Prometheus metrics |
| `GET /internal/cdc/dead-letter` | Paginated DLQ list |
| `POST /internal/cdc/dead-letter/:id/reprocess` | Re-publish event to main stream |
| `POST /internal/cdc/dead-letter/:id/discard` | Mark resolved |
| `GET /internal/cdc/dead-letter/stats` | DLQ stats by error class |
| `POST /internal/cdc/backfill/start` | Trigger manual backfill |

**Prometheus metrics to expose:**

| Metric | Type | Labels |
|---|---|---|
| `cdc_sync_lag_seconds` | Gauge | `consumer_group` |
| `cdc_stream_depth` | Gauge | `stream_key` |
| `cdc_events_processed_total` | Counter | `table`, `action` |
| `cdc_events_failed_total` | Counter | `table`, `error_class` |
| `cdc_batch_duration_seconds` | Histogram | `consumer_group` |
| `cdc_typeql_operations_total` | Counter | `operation_type` |
| `cdc_dead_letter_depth` | Gauge | `stream_key` |
| `cdc_consumer_pending` | Gauge | `consumer_id` |

**Alert thresholds** (emit to `CDC_ALERT_WEBHOOK_URL` via POST if set):

| Condition | Threshold | Severity |
|---|---|---|
| Sync lag | > `CDC_LAG_WARN_SECS` (60s) | warning |
| Sync lag | > `CDC_LAG_CRITICAL_SECS` (300s) | critical |
| DLQ depth | > `CDC_DLQ_WARN_DEPTH` (100) | warning |
| DLQ depth | > `CDC_DLQ_CRITICAL_DEPTH` (1000) | critical |
| Consumer stalled | Idle > 120s with pending > 100 | warning |
| `data_integrity` DLQ entry written | Any | critical |
| Consumer loop stopped unexpectedly | Any | critical |

---

### Component 21: `main.rs` — Entry Point

```rust
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing with JSON output for production
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    // Load config from env
    let config = CdcConfig::from_env()?;

    // Connect to dependencies
    let pg_pool = sqlx::PgPool::connect(&config.database_url).await?;
    let redis_client = redis::Client::open(config.redis_url.as_str())?;
    let typedb_pool = veracity_typedb::TypeDbPool::connect(&config.into_typedb_config()).await?;

    // Create consumer group (idempotent — BUSYGROUP is OK)
    let mut redis_conn = redis_client.get_multiplexed_async_connection().await?;
    setup_consumer_group(&mut redis_conn, &config).await?;

    // Wire components
    let dlq = Arc::new(PostgresDlq::new(pg_pool.clone()));
    let pending_queue = Arc::new(Mutex::new(PendingQueue::new()));
    let transformer = CdcTransformer::new(pg_pool.clone());
    let checkpoint = SyncCheckpoint::new(redis_client.clone());

    // Spawn staging publisher
    let publisher_handle = tokio::spawn(
        StagingPublisher::new(pg_pool.clone(), redis_client.clone(), config.clone()).run()
    );

    // Spawn CDC consumer
    let consumer_handle = tokio::spawn(
        CdcConsumer::new(
            redis_client.clone(),
            typedb_pool.clone(),
            transformer,
            dlq.clone(),
            pending_queue.clone(),
            checkpoint,
            config.clone(),
        ).run()
    );

    // Spawn backfill scanner if enabled
    if config.backfill_enabled {
        tokio::spawn(
            BackfillScanner::new(pg_pool.clone(), redis_client.clone(), config.clone())
                .run_full_backfill()
        );
    }

    // Spawn health monitor (HTTP server)
    let health_handle = tokio::spawn(
        HealthMonitor::new(pg_pool.clone(), redis_client.clone(), typedb_pool.clone(), config.clone())
            .serve()
    );

    // Wait for SIGTERM or SIGINT; then drain and exit
    tokio::select! {
        _ = signal::ctrl_c() => { tracing::info!("SIGINT received"); }
        _ = shutdown_signal() => { tracing::info!("SIGTERM received"); }
    }

    // Graceful shutdown: wait up to 30s for in-flight batch
    tokio::time::timeout(
        Duration::from_secs(30),
        futures::future::join_all([publisher_handle, consumer_handle, health_handle]),
    ).await.ok();

    Ok(())
}
```

---

## Type Definitions

```rust
/// The complete CDC event as published to Redis Streams (deserialized by the consumer).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CdcEvent {
    pub event_type: String,
    pub source_table: String,
    pub batch_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub row_count: Option<i32>,
    pub min_created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub max_created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub staging_id: i64,
}

/// A processed batch ready to be committed to TypeDB.
pub struct TransformedBatch {
    pub events: Vec<CdcEvent>,
    pub ops: Vec<TypeqlOp>,   // Topologically sorted
    pub stream_ids: Vec<String>,  // Redis Streams message IDs (for XACK)
}

/// Result of processing a single TypeqlOp.
pub enum OpResult {
    Success { produces: Option<TypedbRef> },
    DependencyMissing { wait_for: TypedbRef },
    PermanentFailure { error: CdcError },
}
```

---

## Example Usage

### Running the worker

```bash
export DATABASE_URL="postgres://veracity:secret@localhost:5432/veracity"
export REDIS_URL="redis://localhost:6379"
export TYPEDB_HOST="localhost"
export TYPEDB_DATABASE="veracity"
export CDC_CONSUMER_ID="worker-1"

cargo run -p cdc-worker
```

### Triggering backfill after TypeDB restore

```bash
export CDC_BACKFILL_ENABLED=true
cargo run -p cdc-worker

# Or via admin endpoint while worker is running:
curl -X POST http://localhost:9090/internal/cdc/backfill/start
```

### Checking health

```bash
curl http://localhost:9090/health
# Returns:
# {
#   "healthy": true,
#   "sync_lag_seconds": 4,
#   "stream_depth": 847,
#   "consumer_group": "typedb-sync",
#   "dead_letter_depth": 2
# }
```

### Inspecting and reprocessing DLQ

```bash
# List unresolved entries
curl http://localhost:9090/internal/cdc/dead-letter

# Reprocess a specific entry
curl -X POST http://localhost:9090/internal/cdc/dead-letter/42/reprocess

# Mark as discarded
curl -X POST http://localhost:9090/internal/cdc/dead-letter/42/discard \
  -H "Content-Type: application/json" \
  -d '{"note": "Stale test data, entity no longer exists in PG"}'
```

---

## Acceptance Criteria

### Build

- [ ] `cargo check -p cdc-worker` passes
- [ ] `cargo build -p cdc-worker` produces a binary
- [ ] No `unwrap()` calls in non-test code; all errors propagate via `?`

### Schema / SQL

- [ ] `cdc_staging_events` table exists with partial index on `published = FALSE`
- [ ] `cdc_dead_letter_queue` table exists with indexes on unresolved and event_type
- [ ] `cdc_delete_log` table exists
- [ ] `cdc_sync_cursors` table exists
- [ ] `extracted_entities` table exists with batch_id column
- [ ] `entity_links` table exists with subject/object FKs to extracted_entities
- [ ] `evidence_lifecycle_events` table exists
- [ ] PG trigger `cdc_articles_insert` fires on INSERT to articles and writes to cdc_staging_events
- [ ] PG trigger `cdc_workspaces_insert` fires on INSERT to workspaces
- [ ] PG trigger `cdc_notify_delete` fires on DELETE to extracted_entities, claims, entity_links
- [ ] PG trigger `cdc_lifecycle_events_insert` fires on INSERT to evidence_lifecycle_events

### Publisher

- [ ] Staging publisher polls `cdc_staging_events WHERE published = FALSE` on a 100ms interval
- [ ] Publisher publishes events to `veracity:cdc:events` Redis stream via XADD
- [ ] Publisher marks rows `published = TRUE` after successful XADD
- [ ] Publisher rejects events with empty `user_id` (writes to DLQ, skips the row)
- [ ] Publisher acquires `pg_try_advisory_lock(42)` on startup to prevent multi-instance races

### Consumer

- [ ] Consumer creates consumer group with `XGROUP CREATE ... MKSTREAM` on startup (BUSYGROUP error ignored)
- [ ] Consumer uses XREADGROUP with batch_size=100 and block timeout=5000ms
- [ ] Consumer calls XAUTOCLAIM for stale pending messages (idle > 60s)
- [ ] Consumer ACKs messages only after successful TypeDB write transaction commit
- [ ] Consumer does NOT ACK on transient errors (allows redelivery)
- [ ] Consumer handles SIGTERM gracefully: drains in-flight batch (max 30s), then exits

### Transformer

- [ ] `articles → source-document` inserts correct TypeDB attributes; nullable columns omitted when NULL
- [ ] `extracted_entities` maps `person`/`organization`/`geo-location`/`event`/`concept` to correct TypeDB subtypes
- [ ] Unknown `entity_type` values produce `extracted-entity` with `has entity-type` attribute
- [ ] `claims` produces three TypeqlOp entries: claim entity, claim-source relation, claim-about relation
- [ ] `claim-about` op is placed in pending queue when subject entity is not found in PG join
- [ ] `entity_links` produces two TypeqlOp entries: extracted-link and provenance
- [ ] Typed entity-link subtypes (`affiliation`, `funding`, etc.) are used when link_type matches
- [ ] `workspaces` produces workspace anchor node
- [ ] All inserts use idempotent `not { ... }` guard pattern
- [ ] Datetime values are formatted as ISO 8601 UTC without timezone offset before TypeQL insertion
- [ ] Every TypeDB insert includes `has user-id` — enforced by transformer, not caller
- [ ] Topological sort places layer-0 ops before layer-1, layer-1 before layer-2
- [ ] Hard delete issues relation cascade before entity delete (correct order)
- [ ] GDPR account purge issues relation delete before entity delete and runs verification count

### Retry / DLQ

- [ ] Transient errors retry with 1s / 2s / 4s backoff, up to 3 attempts per op
- [ ] After 3 per-op retries, event is promoted to batch-level retry (up to 5 attempts)
- [ ] After batch-level retries exhausted, event is written to cdc_dead_letter_queue
- [ ] DependencyNotFound errors go to pending queue (not DLQ), with wait_for set correctly
- [ ] Pending ops older than `CDC_DEPENDENCY_TIMEOUT_SECS` (1 hour) are DLQ'd with `dependency_timeout`
- [ ] DLQ entries include full original payload as JSONB, error_class, consumer_id, retry_count
- [ ] `data_integrity` errors (missing user_id) trigger immediate alert (not just DLQ entry)

### Backfill

- [ ] `CDC_BACKFILL_ENABLED=true` starts full-table backfill on startup
- [ ] Backfill processes tables in dependency order: workspaces → articles → entities → claims → links → lifecycle
- [ ] Backfill uses cursor-based pagination (`WHERE created_at > $cursor ORDER BY created_at LIMIT $batch_size`)
- [ ] Cursor is persisted to `cdc_sync_cursors` after each batch
- [ ] On restart with `CDC_BACKFILL_ENABLED=true`, backfill resumes from the stored cursor
- [ ] All backfill inserts are idempotent (re-scanning already-synced data produces no net effect)

### Sync Checkpoint

- [ ] After TypeDB write transaction commit, `veracity:cdc:sync:<batch_id>` is SET with 1-hour TTL
- [ ] Checkpoint stream `veracity:cdc:sync-checkpoints` is appended with `batch_id` and `completed_at`

### Health / Metrics

- [ ] `GET /health` returns JSON with `sync_lag_seconds`, `stream_depth`, `dead_letter_depth`
- [ ] `GET /metrics` returns Prometheus-format metrics for all 8 metric types listed above
- [ ] Health endpoint starts on `CDC_HEALTH_PORT` (default 9090)
- [ ] Alert webhook is POSTed when lag exceeds threshold (if `CDC_ALERT_WEBHOOK_URL` is set)

### Tests

- [ ] Unit test: transformer produces correct TypeQL for an article INSERT
- [ ] Unit test: transformer produces correct TypeQL for a person entity INSERT
- [ ] Unit test: transformer produces correct TypeQL for a claim INSERT (3 ops, correct layers)
- [ ] Unit test: transformer produces correct TypeQL for an entity_link INSERT (2 ops, correct layers)
- [ ] Unit test: topological sort places provenance (layer 2) after entity-link (layer 1) after entities (layer 0)
- [ ] Unit test: hard delete produces relation delete before entity delete
- [ ] Unit test: `ExponentialBackoff::next_delay()` returns None after `max_attempts`
- [ ] Unit test: `PendingQueue::resolve()` returns blocked ops when prerequisite is provided
- [ ] Unit test: `CdcError::is_transient()` returns true for TypeDB/Redis/PG connection errors
- [ ] Integration test (marked `#[ignore]`): full pipeline test — insert PG row, verify TypeDB entity created

---

---

## Critical Implementation Patterns

### Delete Processing Protocol

After reading unprocessed rows from `cdc_delete_log`:

1. Generate TypeQL delete operations
2. Execute against TypeDB in a single write transaction
3. **Only after TypeDB transaction commits successfully**:
   ```sql
   UPDATE cdc_delete_log SET processed = TRUE, processed_at = NOW()
   WHERE id = ANY($processed_ids)
   ```
4. If TypeDB commit fails, the `cdc_delete_log` rows remain unprocessed for retry on next cycle.
5. If the consumer crashes between TypeDB commit and the UPDATE, rows will be re-processed on restart — this is safe because deletes are idempotent.

### TypeQL String Escaping — Security Requirement

All user-controlled strings (title, url, author, claim text, entity names) interpolated into TypeQL queries MUST be escaped. Use an `escape_typeql_string()` function in `transformer/mod.rs`.

**Required escaping:**
| Input | Output | Why |
|-------|--------|-----|
| `\` | `\\` | Backslash escape |
| `"` | `\"` | Quote escape (strings are double-quoted in TypeQL) |
| newline | `\n` | Control character |
| carriage return | `\r` | Control character |
| tab | `\t` | Control character |

**Example usage:**
```rust
let escaped_title = escape_typeql_string(&row.title);
let typeql = format!(
    r#"$doc isa source-document, has title "{escaped_title}""#
);
```

**Unit tests required:**
- Backslash in title: `"word\break"` → `"word\\break"` in query
- Quotes in author: `Author "A" said` → `Author \"A\" said` in query
- Newlines in text: `"line1\nline2"` → `"line1\\nline2"` in query

### Consumer Handler: TypeqlOp Execution Pattern

The handler routes TypeqlOp based on which clauses are `Some()`:

| `delete_clause` | `insert_clause` | TypeQL assembled |
|-----------------|-----------------|------------------|
| `None` | `None` | `{typeql}` (complete statement) |
| `None` | `Some(ins)` | `match {typeql}; insert {ins};` |
| `Some(del)` | `None` | `match {typeql}; delete {del};` |
| `Some(del)` | `Some(ins)` | `match {typeql}; delete {del}; insert {ins};` |

The handler NEVER searches for or splits on the word "delete" in the query string.

---

## Dependencies

- **Blocks this depends on:** Block 1 (`crates/typedb` / `veracity-typedb`)
- **New workspace member:** `crates/cdc-worker`
- **New dependencies to add to root `Cargo.toml` workspace.dependencies:**
  - `redis = { version = "0.27", features = ["tokio-comp", "streams", "aio"] }`
  - `sqlx = { version = "0.8", features = ["runtime-tokio-native-tls", "postgres", "uuid", "chrono", "json"] }`
  - `axum = "0.7"`
  - `prometheus = "0.13"`
  - `tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }`
  - `tokio-util = { version = "0.7", features = ["rt"] }`
- **Workspace deps used:** `tokio`, `serde`, `serde_json`, `thiserror`, `anyhow`, `tracing`, `uuid`, `chrono`, `async-trait`
