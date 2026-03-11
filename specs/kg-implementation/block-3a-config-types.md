# Block 3a: CDC Worker Scaffolding (Cargo.toml, config.rs, error.rs, main.rs)

## Overview

Create the `crates/cdc-worker` binary crate with its project structure, configuration loader, error types, and entry point. This is pure scaffolding — no business logic. The goal is a crate that compiles (`cargo check -p cdc-worker`) and wires up the dependency connections (PG, Redis, TypeDB) without processing any events yet.

## References

- Parent spec: `specs/kg-implementation/block-3-cdc-pipeline.md` (Components 3, 4, 5, 21)
- Block 1 spec: `specs/kg-implementation/block-1-typedb-client.md` — `veracity-typedb` crate (required dependency)
- Workspace root: `Cargo.toml` — must add `crates/cdc-worker` to workspace members

## Files to Create

```
crates/cdc-worker/
├── Cargo.toml
└── src/
    ├── main.rs
    ├── config.rs
    └── error.rs
```

## Files to Modify

- `Cargo.toml` (workspace root) — add `crates/cdc-worker` to `workspace.members` and add new workspace dependencies

## Implementation Details

### 1. `Cargo.toml`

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

Add these to the workspace root `Cargo.toml` under `[workspace.dependencies]` if not already present:

- `redis = { version = "0.27", features = ["tokio-comp", "streams", "aio"] }`
- `sqlx = { version = "0.8", features = ["runtime-tokio-native-tls", "postgres", "uuid", "chrono", "json"] }`
- `axum = "0.7"`
- `prometheus = "0.13"`
- `tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }`
- `tokio-util = { version = "0.7", features = ["rt"] }`

### 2. `config.rs`

All configuration is loaded from environment variables. No defaults for secrets. Load using `std::env::var` with explicit error messages. Do NOT use dotenv — env vars come from the deployment environment.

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

Implement `CdcConfig::from_env() -> Result<Self, CdcError>`. Use helper functions for required vs optional env vars with defaults.

### 3. `error.rs`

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
```

Implement these methods on `CdcError`:

- `is_transient(&self) -> bool` — returns true for TypeDbConnection, TypeDbTransaction, Redis, Postgres, Timeout
- `is_dependency_error(&self) -> bool` — returns true for DependencyNotFound
- `error_class(&self) -> &'static str` — returns one of: `"transient"`, `"dependency"`, `"dependency_timeout"`, `"transformation"`, `"schema_violation"`, `"data_integrity"`, `"config"`

Define `pub type Result<T> = std::result::Result<T, CdcError>;`

### 4. `main.rs`

Stub entry point that:

1. Initializes tracing with JSON output (`tracing_subscriber::fmt().with_env_filter(...).json().init()`)
2. Loads `CdcConfig::from_env()`
3. Connects to PG via `sqlx::PgPool::connect()`
4. Connects to Redis via `redis::Client::open()`
5. Connects to TypeDB via `veracity_typedb::TypeDbPool::connect()`
6. Logs startup message with connection info
7. Waits for SIGTERM/SIGINT using `tokio::select!` and `tokio::signal`
8. Exits cleanly

Leave TODO comments for spawning publisher, consumer, health monitor, and backfill scanner — those are wired in later sub-tasks.

```rust
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    let config = CdcConfig::from_env()?;

    let pg_pool = sqlx::PgPool::connect(&config.database_url).await?;
    let redis_client = redis::Client::open(config.redis_url.as_str())?;
    let typedb_pool = veracity_typedb::TypeDbPool::connect(&config.into_typedb_config()).await?;

    tracing::info!("CDC worker started");

    // TODO: spawn publisher, consumer, health monitor, backfill scanner (Block 3b-3f)

    tokio::select! {
        _ = tokio::signal::ctrl_c() => { tracing::info!("SIGINT received"); }
    }

    Ok(())
}
```

## Acceptance Criteria

- [ ] `cargo check -p cdc-worker` passes
- [ ] `cargo build -p cdc-worker` produces a binary
- [ ] No `unwrap()` calls in non-test code; all errors propagate via `?`
- [ ] `CdcConfig::from_env()` loads all fields from env vars with correct defaults
- [ ] `CdcError::is_transient()` returns true for TypeDB/Redis/PG connection errors
- [ ] `CdcError::error_class()` returns correct class string for each variant
- [ ] Unit test: `CdcError::is_transient()` returns true for TypeDB/Redis/PG connection errors
- [ ] Unit test: `CdcError::is_transient()` returns false for Transformation errors
