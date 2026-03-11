# Block 2b: PostgreSQL Migration Tracker (`tracker.rs`)

## Overview

Implement `crates/migrate/src/tracker.rs` — the module that owns all interaction with the `typedb_schema_migrations` PostgreSQL table. This is pure SQL via `sqlx`; there is no TypeDB interaction in this module. The tracker records which migrations have been applied, when, by whom, and with what checksum, enabling the `apply` and `status` commands to determine pending work and detect tampering.

## Prerequisites

- Block 2a must be complete: `crates/migrate` crate compiles, `error.rs` and `migration.rs` types exist.

## Files to Create

```
crates/migrate/src/tracker.rs
```

## Files to Modify

```
crates/migrate/src/main.rs   — add `pub mod tracker;` declaration
```

## Implementation Details

### 1. DDL — Tracking Table

The `ensure_table()` method executes this DDL. It uses `CREATE TABLE IF NOT EXISTS` so it is idempotent and safe to run on every invocation.

```sql
CREATE TABLE IF NOT EXISTS typedb_schema_migrations (
    version        INTEGER PRIMARY KEY,
    description    TEXT NOT NULL,
    applied_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    applied_by     TEXT NOT NULL,
    checksum       TEXT NOT NULL,
    duration_ms    INTEGER,
    is_undo        BOOLEAN NOT NULL DEFAULT FALSE,
    notes          TEXT
);

CREATE INDEX IF NOT EXISTS idx_typedb_schema_migrations_applied_at
  ON typedb_schema_migrations (applied_at DESC);
```

### 2. `tracker.rs` — Full API

```rust
use sqlx::PgPool;
use crate::error::Result;
use crate::migration::MigrationFile;

pub struct Tracker {
    pool: PgPool,
}

#[derive(Debug, Clone)]
pub struct AppliedMigration {
    pub version: u32,
    pub description: String,
    pub applied_at: chrono::DateTime<chrono::Utc>,
    pub applied_by: String,
    pub checksum: String,
    pub duration_ms: Option<i32>,
    pub is_undo: bool,
}

impl Tracker {
    /// Connect to PostgreSQL and return a Tracker instance.
    /// Does NOT call ensure_table() automatically — the caller must do that.
    pub async fn connect(pg_url: &str) -> Result<Self>;

    /// Create the tracking table if it does not exist (idempotent DDL).
    pub async fn ensure_table(&self) -> Result<()>;

    /// Return all applied migration records, ordered by version ascending.
    pub async fn applied(&self) -> Result<Vec<AppliedMigration>>;

    /// Return the highest applied version number, or 0 if none.
    pub async fn current_version(&self) -> Result<u32>;

    /// Record a successfully applied migration.
    pub async fn record_applied(
        &self,
        migration: &MigrationFile,
        duration_ms: u64,
    ) -> Result<()>;

    /// Remove a migration record (used by rollback).
    pub async fn remove(&self, version: u32) -> Result<()>;

    /// Mark a migration as applied without re-executing it (repair).
    pub async fn repair(
        &self,
        version: u32,
        description: &str,
        checksum: &str,
        notes: Option<&str>,
    ) -> Result<()>;
}
```

### 3. Method Implementation Notes

#### `connect`
- Use `sqlx::PgPool::connect(pg_url).await` to create a connection pool.
- Map connection errors via the `From<sqlx::Error>` impl on `MigrateError`.

#### `ensure_table`
- Execute the DDL above using `sqlx::query(DDL).execute(&self.pool).await`.
- The DDL is two statements (CREATE TABLE, CREATE INDEX). Execute them separately or as a single multi-statement query.

#### `applied`
- Query: `SELECT version, description, applied_at, applied_by, checksum, duration_ms, is_undo FROM typedb_schema_migrations ORDER BY version ASC`
- Use `sqlx::query_as!` or manual `sqlx::query().fetch_all()` with row mapping.
- Map `version` from `i32` (PostgreSQL INTEGER) to `u32` via `as u32`.

#### `current_version`
- Query: `SELECT COALESCE(MAX(version), 0) as version FROM typedb_schema_migrations`
- Returns `0` when table is empty.

#### `record_applied`
- Query:
  ```sql
  INSERT INTO typedb_schema_migrations (version, description, applied_by, checksum, duration_ms, is_undo)
  VALUES ($1, $2, $3, $4, $5, $6)
  ```
- The `applied_by` value comes from the `hostname` crate: `hostname::get()?.to_string_lossy().to_string()`.
- In CI environments, override `applied_by` with the `CI_APPLIED_BY` env var. Detection: if `std::env::var("CI").is_ok()`, use `std::env::var("CI_APPLIED_BY").unwrap_or_else(|_| "ci".to_string())`.
- The `is_undo` field is `false` for forward migrations. Undo migrations (filenames containing `-undo-`) would set `is_undo = true`, but that logic lives in the caller (commands/apply.rs), not here. The `record_applied` method always sets `is_undo = false`.
- Cast `duration_ms: u64` to `i32` (safe — migration durations won't exceed 2^31 ms).

#### `remove`
- Query: `DELETE FROM typedb_schema_migrations WHERE version = $1`

#### `repair`
- Query:
  ```sql
  INSERT INTO typedb_schema_migrations (version, description, applied_by, checksum, notes)
  VALUES ($1, $2, $3, $4, $5)
  ON CONFLICT (version) DO UPDATE SET checksum = $4, notes = $5
  ```
- Uses `applied_by` from hostname (same logic as `record_applied`).

### 4. Type Mapping Notes

PostgreSQL `INTEGER` maps to Rust `i32` in sqlx. The `version` field is stored as `i32` in the database but exposed as `u32` in the Rust API (migration versions are always non-negative). Cast at the boundary:
- Reading: `row.get::<i32, _>("version") as u32`
- Writing: `version as i32`

PostgreSQL `TIMESTAMPTZ` maps to `chrono::DateTime<chrono::Utc>` when the `chrono` feature is enabled on sqlx.

PostgreSQL `BOOLEAN` maps to Rust `bool`.

## Acceptance Criteria

- [ ] `cargo check -p veracity-migrate` passes with `tracker.rs` included
- [ ] `Tracker::connect()` establishes a PostgreSQL connection pool
- [ ] `Tracker::ensure_table()` creates the `typedb_schema_migrations` table idempotently
- [ ] `Tracker::applied()` returns all records ordered by version ascending
- [ ] `Tracker::current_version()` returns 0 when no migrations are recorded
- [ ] `Tracker::record_applied()` inserts a row with correct hostname/CI detection
- [ ] `Tracker::remove()` deletes a migration record by version
- [ ] `Tracker::repair()` upserts a migration record
- [ ] All public items have doc comments
