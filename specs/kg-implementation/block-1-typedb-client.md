# Block 1: TypeDB Client Foundation (`crates/typedb`)

## Overview

Create a new workspace crate `crates/typedb` (`veracity-typedb`) that wraps the official `typedb-driver` with Veracity-specific abstractions: connection pooling, a typed query builder that **mandatorily injects `user-id`** into every query, transaction helpers, and health checks. This crate is the prerequisite for ALL other KG implementation blocks.

## References

- Schema: `schemas/typedb/veracity-schema.tql` — entity types, relations, attributes
- Functions: `schemas/typedb/veracity-functions.tql` — 49 inference functions
- Design docs: `docs/design/query-router.md` (§Session Pool Separation), `docs/design/cdc-pipeline.md`
- ADR: `docs/0008-knowledge-graph-typedb.md`
- Existing config pattern: `crates/api/src/config.rs`
- Existing error pattern: `crates/core/src/error.rs` (if exists, otherwise use `thiserror` directly)

## Files to Create

```
crates/typedb/
├── Cargo.toml
└── src/
    ├── lib.rs           — Public API re-exports
    ├── config.rs        — TypeDB connection configuration
    ├── pool.rs          — Connection pool (read/write separation)
    ├── query.rs         — Query builder with mandatory user-id injection
    ├── transaction.rs   — Transaction helpers (read/write/schema)
    ├── health.rs        — Health check and readiness probe
    ├── error.rs         — Error types
    └── types.rs         — Common TypeDB result types
```

## Files to Modify

- `Cargo.toml` (root) — Add `crates/typedb` to workspace members and add `typedb-driver` to workspace dependencies
- `crates/api/Cargo.toml` — Add `veracity-typedb` dependency
- `crates/api/src/config.rs` — Add TypeDB config fields (read existing TYPEDB_* env vars that are already defined but unused)

## Implementation Details

### 1. `Cargo.toml`

```toml
[package]
name = "veracity-typedb"
version.workspace = true
edition.workspace = true
license.workspace = true

[dependencies]
typedb-driver = "3.8.1"
tokio = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
thiserror = { workspace = true }
tracing = { workspace = true }
uuid = { workspace = true }
chrono = { workspace = true }
```

### 2. `error.rs`

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum TypeDbError {
    #[error("TypeDB connection failed: {0}")]
    Connection(String),

    #[error("TypeDB query failed: {0}")]
    Query(String),

    #[error("TypeDB transaction failed: {0}")]
    Transaction(String),

    #[error("TypeDB schema error: {0}")]
    Schema(String),

    #[error("Missing user-id in query context")]
    MissingUserId,

    #[error("TypeDB health check failed: {0}")]
    HealthCheck(String),

    #[error("TypeDB driver error: {0}")]
    Driver(#[from] typedb_driver::Error),
}

pub type Result<T> = std::result::Result<T, TypeDbError>;
```

### 3. `config.rs`

Configuration loaded from environment variables. Must match the env vars already defined in `docker-compose.yml` and `.env.example`:

```rust
pub struct TypeDbConfig {
    /// TypeDB host (default: "localhost")
    pub host: String,
    /// TypeDB port (default: 1729)
    pub port: u16,
    /// Database name (default: "veracity")
    pub database: String,
    /// Max connections in the read pool (default: 12)
    pub read_pool_size: usize,
    /// Max connections in the write pool (default: 4)
    pub write_pool_size: usize,
    /// Connection timeout in seconds (default: 10)
    pub connect_timeout_secs: u64,
    /// Query timeout in seconds (default: 30)
    pub query_timeout_secs: u64,
}
```

Load from env: `TYPEDB_HOST`, `TYPEDB_PORT`, `TYPEDB_DATABASE`, plus optional `TYPEDB_READ_POOL_SIZE`, `TYPEDB_WRITE_POOL_SIZE`.

### 4. `pool.rs` — Connection Pool

TypeDB 3.x driver manages its own connection to the server. Our "pool" is a managed wrapper that:

1. Holds a `typedb_driver::TypeDB` driver instance (the driver itself handles multiplexing)
2. Separates read vs write operations through different database sessions
3. Provides `read_transaction()` and `write_transaction()` methods
4. Implements health checking

**IMPORTANT**: Read the `typedb-driver` 3.8.1 API carefully. TypeDB 3.x driver API is:
```rust
// Connect
let driver = typedb_driver::TypeDB::new("localhost:1729", Credentials::new("admin","password")).await?;
// or for open-source (no auth):
let driver = typedb_driver::TypeDB::new_unencrypted("localhost:1729").await?;

// Database operations
driver.databases().create("veracity").await?;
let db = driver.databases().get("veracity").await?;

// Transactions
let tx = driver.transaction(db.name(), TransactionType::Read).await?;
let answer = tx.query("match $x isa person; fetch $x: name;").await?;
tx.commit().await?; // for write transactions
```

**Read the typedb-driver crate source/docs** to confirm the exact API before implementing. The above is approximate — the actual method signatures may differ in 3.8.1.

```rust
pub struct TypeDbPool {
    driver: typedb_driver::TypeDB,
    database: String,
}

impl TypeDbPool {
    pub async fn connect(config: &TypeDbConfig) -> Result<Self>;

    /// Start a read transaction
    pub async fn read_transaction(&self) -> Result<TypeDbTransaction>;

    /// Start a write transaction
    pub async fn write_transaction(&self) -> Result<TypeDbTransaction>;

    /// Check if TypeDB is reachable and database exists
    pub async fn health_check(&self) -> Result<HealthStatus>;
}
```

### 5. `query.rs` — Query Builder (CRITICAL)

The query builder is the **security boundary** for multi-tenancy. Every query that touches user data MUST include user-id filtering. The builder makes this impossible to forget.

```rust
/// A query that is guaranteed to include user-id scoping.
/// Cannot be constructed without a user_id.
pub struct ScopedQuery {
    user_id: String,
    typeql: String,
}

impl ScopedQuery {
    /// Create a new scoped query. The user_id is injected into the query.
    pub fn new(user_id: &str, typeql: &str) -> Self;

    /// Get the final TypeQL string with user-id parameter binding
    pub fn to_typeql(&self) -> &str;
}

/// Builder for constructing TypeQL queries with mandatory user-id.
pub struct QueryBuilder {
    user_id: String,
}

impl QueryBuilder {
    /// Create a query builder scoped to a user.
    pub fn for_user(user_id: &str) -> Self;

    /// Build a match query. The builder automatically adds user-id filtering.
    pub fn match_query(&self, pattern: &str) -> ScopedQuery;

    /// Build an insert query with user-id on all inserted entities/relations.
    pub fn insert_query(&self, pattern: &str) -> ScopedQuery;

    /// Build a delete query scoped to user.
    pub fn delete_query(&self, pattern: &str) -> ScopedQuery;

    /// Build a fetch query (match + fetch).
    pub fn fetch_query(&self, match_pattern: &str, fetch_clause: &str) -> ScopedQuery;

    /// Build a function call query.
    pub fn function_call(&self, function_name: &str, args: &[&str]) -> ScopedQuery;
}
```

**Key design constraint**: The `ScopedQuery` type should NOT have a public constructor that takes raw TypeQL without a user_id. All paths to creating a query go through `QueryBuilder::for_user()`. This is the architectural enforcement of multi-tenancy.

**Exception**: Schema queries (define/redefine) don't need user-id scoping. Provide a separate `SchemaQuery` type for those.

### 6. `transaction.rs` — Transaction Helpers

Wraps `typedb_driver` transactions with ergonomic methods:

```rust
pub struct TypeDbTransaction {
    inner: /* typedb_driver transaction type */,
}

impl TypeDbTransaction {
    /// Execute a scoped query and return results
    pub async fn execute(&self, query: &ScopedQuery) -> Result<QueryResult>;

    /// Execute a scoped query and return the first result
    pub async fn execute_one(&self, query: &ScopedQuery) -> Result<Option<QueryRow>>;

    /// Execute a scoped query and check if any results exist
    pub async fn exists(&self, query: &ScopedQuery) -> Result<bool>;

    /// Commit a write transaction
    pub async fn commit(self) -> Result<()>;

    /// Rollback (close without commit)
    pub async fn rollback(self) -> Result<()>;
}
```

### 7. `health.rs`

```rust
#[derive(Debug, Clone, serde::Serialize)]
pub struct HealthStatus {
    pub connected: bool,
    pub database_exists: bool,
    pub schema_loaded: bool,
    pub latency_ms: u64,
}

/// Check TypeDB health. Used by the /health API endpoint.
pub async fn check_health(pool: &TypeDbPool) -> HealthStatus;
```

### 8. `types.rs` — Common Result Types

Thin wrappers around TypeDB driver result types for ergonomic use:

```rust
/// A row from a TypeDB query result
pub struct QueryRow {
    // Wrapper around typedb_driver concept/value types
}

/// A collection of query results
pub struct QueryResult {
    pub rows: Vec<QueryRow>,
}
```

These should provide methods to extract typed values: `get_string("attribute_name")`, `get_datetime("attribute_name")`, `get_double("attribute_name")`, etc.

## Testing

Create tests in `crates/typedb/src/lib.rs` or a `tests/` directory:

1. **Unit tests** (no TypeDB required):
   - `QueryBuilder` correctly injects user-id into match patterns
   - `QueryBuilder` correctly injects user-id into insert patterns
   - `ScopedQuery` cannot be constructed without user-id
   - `TypeDbConfig` loads defaults correctly
   - `TypeDbConfig` reads env vars correctly

2. **Integration tests** (require running TypeDB — mark with `#[ignore]`):
   - Connect to TypeDB, create database, verify health check
   - Execute a simple match query
   - Insert and read back an entity

## Acceptance Criteria

- [ ] `crates/typedb` compiles as part of the workspace (`cargo check -p veracity-typedb`)
- [ ] Root `Cargo.toml` updated with new workspace member and `typedb-driver` dependency
- [ ] `QueryBuilder::for_user()` is the only way to create user-data queries
- [ ] No public API allows raw TypeQL execution without user-id scoping (except `SchemaQuery`)
- [ ] Config reads from `TYPEDB_HOST`, `TYPEDB_PORT`, `TYPEDB_DATABASE` env vars
- [ ] Health check function returns structured status
- [ ] Read/write transaction separation implemented
- [ ] Unit tests pass (`cargo test -p veracity-typedb`)
- [ ] Doc comments on all public items
- [ ] Error types use `thiserror`

## Dependencies

- **Blocks**: None (this is the foundation)
- **New crate**: `typedb-driver = "3.8.1"` (add to workspace deps)
- **Workspace deps used**: `tokio`, `serde`, `serde_json`, `thiserror`, `tracing`, `uuid`, `chrono`
