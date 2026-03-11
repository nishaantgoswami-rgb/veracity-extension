# Block 2: Schema Deployment CLI (`crates/migrate`)

## Overview

Create a new binary crate `crates/migrate` that builds the `veracity-migrate` executable. This CLI applies TypeDB schema files and numbered migration files to a live TypeDB database, tracks applied migrations in a PostgreSQL table (`typedb_schema_migrations`), and reflects the current schema version back into TypeDB via a singleton `schema-metadata` entity. It is the operational tool for every schema change across all environments — local development, CI, staging, and production. Without it, schema changes are applied by hand with no ordering guarantee and no record of what state the database is in.

## References

- Design doc: `docs/design/schema-migration.md` — full migration strategy, safety classification, rollback procedures
- Schema: `schemas/typedb/veracity-schema.tql` — canonical full schema (always current)
- Functions: `schemas/typedb/veracity-functions.tql` — inference functions
- Migrations dir: `schemas/typedb/migrations/` — numbered incremental migration files (to be created)
- Existing config pattern: `crates/api/src/config.rs`
- Block 1 spec: `specs/kg-implementation/block-1-typedb-client.md`
- Workspace root: `Cargo.toml`

## Files to Create

```
crates/migrate/
├── Cargo.toml
└── src/
    ├── main.rs          — CLI entry point, clap setup, command dispatch
    ├── config.rs        — Config struct loaded from env vars and CLI flags
    ├── commands/
    │   ├── mod.rs       — Re-exports all commands
    │   ├── apply.rs     — `apply` command: apply pending migrations
    │   ├── status.rs    — `status` command: show applied/pending state
    │   ├── validate.rs  — `validate` command: syntax check without side effects
    │   └── fresh.rs     — `fresh` command: apply full schema to empty database
    ├── migration.rs     — Migration file discovery, parsing, and sequencing
    ├── tracker.rs       — PostgreSQL migration tracker (read/write)
    ├── typedb_ops.rs    — TypeDB schema application and schema-metadata update
    └── error.rs         — Error types

schemas/typedb/migrations/
    (directory to create — empty initially, populated as schema evolves)
```

## Files to Modify

- `Cargo.toml` (root) — Add `"crates/migrate"` to `workspace.members` and add `sqlx`, `clap`, `sha2`, `hex`, `tracing-subscriber`, `hostname` to `workspace.dependencies`

## Implementation Details

### 1. `Cargo.toml`

```toml
[package]
name = "veracity-migrate"
version.workspace = true
edition.workspace = true
license.workspace = true

[[bin]]
name = "veracity-migrate"
path = "src/main.rs"

[dependencies]
# TypeDB (Block 1)
veracity-typedb = { path = "../typedb" }

# CLI argument parsing
clap = { version = "4", features = ["derive", "env"] }

# PostgreSQL tracker
sqlx = { version = "0.8", features = ["runtime-tokio", "postgres", "chrono", "macros"] }

# Checksum of migration files
sha2 = "0.10"
hex = "0.4"

# Async runtime
tokio = { workspace = true }

# Serialization
serde = { workspace = true }
serde_json = { workspace = true }

# Error handling
thiserror = { workspace = true }
anyhow = { workspace = true }

# Logging
tracing = { workspace = true }
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }

# Timestamps
chrono = { workspace = true }

# Hostname for migration tracker `applied_by` field
hostname = "0.3"
```

The root `Cargo.toml` must also gain workspace-level entries for `sqlx`, `clap`, `sha2`, `hex`, `tracing-subscriber`, and `hostname` under `[workspace.dependencies]`, following the pattern already used for `tokio`, `serde`, etc.

### 2. Migration File Format

Migration files live in `schemas/typedb/migrations/` and follow the naming pattern:

```
NNNN-description.tql
```

- `NNNN` — zero-padded 4-digit integer, sequential, never reused. The tool halts if sequence gaps are detected.
- `description` — kebab-case human-readable label, used only for display.
- `.tql` — TypeQL source file.

Every migration file must begin with a structured comment header. The tool reads the `Safety:` and `Data-migration:` fields programmatically to enforce required procedures.

**Safe migration header:**
```
# Migration NNNN: [description]
# Safety: SAFE
# Reason: [what changed and why it is safe]
# Rollback: schemas/typedb/migrations/NNNN-undo-[description].tql
```

**Unsafe migration header:**
```
# Migration NNNN: [description]
# Safety: UNSAFE
# Reason: [why it is unsafe — what existing data is affected]
# Data-migration: scripts/data-migrations/NNNN-[description].sh
# Rollback: schemas/typedb/migrations/NNNN-undo-[description].tql
```

If `Safety: UNSAFE` and no `Data-migration:` line is present, the tool halts with an error — this is a mandatory declaration.

### 3. `error.rs`

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum MigrateError {
    #[error("Migration sequence gap: expected {expected}, found {found}")]
    SequenceGap { expected: u32, found: u32 },

    #[error("Modified applied migration: {version} ({description}) checksum changed — applied migrations are immutable")]
    ChecksumMismatch { version: u32, description: String },

    #[error("Unsafe migration {version} missing required Data-migration header field")]
    MissingDataMigration { version: u32 },

    #[error("Migration file not found: {path}")]
    FileNotFound { path: String },

    #[error("Migration directory not found: {path}")]
    DirNotFound { path: String },

    #[error("TypeDB error: {0}")]
    TypeDb(#[from] veracity_typedb::TypeDbError),

    #[error("PostgreSQL error: {0}")]
    Postgres(#[from] sqlx::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Database {name} already has data — use `apply` to migrate, or drop first")]
    DatabaseNotEmpty { name: String },

    #[error("Schema version inconsistency: PostgreSQL tracker says {pg_version}, TypeDB schema-metadata says {typedb_version}")]
    VersionInconsistency { pg_version: u32, typedb_version: u32 },
}

pub type Result<T> = std::result::Result<T, MigrateError>;
```

### 4. `config.rs`

Config is loaded from environment variables, with CLI flags taking precedence. Follow the `from_env()` pattern established in `crates/api/src/config.rs`.

```rust
#[derive(Debug, Clone)]
pub struct MigrateConfig {
    /// PostgreSQL connection URL (DATABASE_URL env var)
    pub pg_url: String,

    /// TypeDB server address, e.g. "localhost:1729" (TYPEDB_HOST env var)
    pub typedb_host: String,

    /// TypeDB database name (TYPEDB_DATABASE env var, default: "veracity")
    pub typedb_database: String,

    /// Path to migrations directory (default: "schemas/typedb/migrations")
    pub migrations_dir: String,

    /// Path to canonical full schema file (default: "schemas/typedb/veracity-schema.tql")
    pub schema_file: String,

    /// Path to functions file (default: "schemas/typedb/veracity-functions.tql")
    pub functions_file: String,
}

impl MigrateConfig {
    pub fn from_env() -> anyhow::Result<Self>;
}
```

Env vars read:
- `DATABASE_URL` — required for PostgreSQL tracker access
- `TYPEDB_HOST` — TypeDB address (default: `localhost:1729`)
- `TYPEDB_DATABASE` — database name (default: `veracity`)
- `MIGRATIONS_DIR` — override migrations path

CLI flags overlay env vars using `clap`'s `env` attribute. The full priority order is: CLI flag > environment variable > hardcoded default.

### 5. `main.rs` — CLI Entry Point

```rust
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "veracity-migrate")]
#[command(about = "TypeDB schema migration tool for Veracity")]
struct Cli {
    /// PostgreSQL connection URL
    #[arg(long, env = "DATABASE_URL")]
    pg_url: Option<String>,

    /// TypeDB server host:port
    #[arg(long, env = "TYPEDB_HOST", default_value = "localhost:1729")]
    typedb_host: String,

    /// TypeDB database name
    #[arg(long, env = "TYPEDB_DATABASE", default_value = "veracity")]
    typedb_database: String,

    /// Path to migrations directory
    #[arg(long, default_value = "schemas/typedb/migrations")]
    migrations_dir: String,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show applied and pending migrations
    Status,
    /// Apply all pending migrations (or a specific version with --version)
    Apply {
        /// Apply only up to this migration version
        #[arg(long)]
        version: Option<u32>,
        /// Print TypeQL that would be executed without applying
        #[arg(long)]
        dry_run: bool,
        /// Skip interactive confirmation for unsafe migrations (use in CI)
        #[arg(long)]
        confirm: bool,
    },
    /// Validate migration files without applying (for CI)
    Validate {
        /// TypeDB host for validation (can be a throwaway instance)
        #[arg(long)]
        typedb_host: Option<String>,
    },
    /// Apply the full canonical schema to an empty database
    Fresh {
        /// Proceed even if database exists (will error if not empty)
        #[arg(long)]
        force: bool,
    },
}
```

`main()` initialises `tracing-subscriber` (respecting `RUST_LOG`), parses the CLI, builds `MigrateConfig`, and dispatches to the appropriate command handler. All commands are `async` and run under `tokio::main`.

### 6. `migration.rs` — Migration Discovery and Parsing

```rust
#[derive(Debug, Clone)]
pub struct MigrationFile {
    /// Parsed version number (the NNNN prefix)
    pub version: u32,
    /// Description parsed from filename (everything after NNNN-)
    pub description: String,
    /// Absolute path to the file
    pub path: PathBuf,
    /// Raw file contents
    pub content: String,
    /// SHA-256 hex digest of content
    pub checksum: String,
    /// Parsed safety classification from header comment
    pub safety: Safety,
    /// Data migration script path, if declared in header
    pub data_migration: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Safety {
    Safe,
    Unsafe,
}

/// Discover and parse all migration files from a directory.
/// Returns files sorted by version number.
/// Errors on sequence gaps or unparseable filenames.
pub fn discover_migrations(dir: &Path) -> Result<Vec<MigrationFile>>;

/// Parse a single migration file: reads content, computes checksum,
/// and extracts header fields.
pub fn parse_migration_file(path: &Path) -> Result<MigrationFile>;

/// Compute SHA-256 hex digest of a string.
pub fn checksum(content: &str) -> String;
```

`discover_migrations` must:
1. Read all `.tql` files from the directory that match `NNNN-*.tql` (ignoring undo files for now).
2. Sort them numerically by version.
3. Verify there are no gaps in the sequence (1, 2, 3 ... N with no skips). Return `MigrateError::SequenceGap` if a gap is found.
4. Return the sorted list.

`parse_migration_file` reads the header comment block (lines starting with `# `) and extracts `Safety:`, `Data-migration:`, and `Rollback:` fields. If `Safety:` is not present, default to `Safe` but emit a `tracing::warn!`.

### 7. `tracker.rs` — PostgreSQL Migration Tracker

This module owns all interaction with the `typedb_schema_migrations` table.

**DDL** (run as part of `fresh` and `apply` bootstrap):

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

Note: The design doc uses `typedb_schema_migrations` (the implementation spec aligns to this). Earlier the prompt mentioned `schema_migrations_typedb` — this spec uses `typedb_schema_migrations` to match the design doc DDL exactly.

```rust
pub struct Tracker {
    pool: sqlx::PgPool,
}

impl Tracker {
    pub async fn connect(pg_url: &str) -> Result<Self>;

    /// Create the tracking table if it does not exist.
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
```

The `record_applied` method reads the current hostname via the `hostname` crate to populate `applied_by`. In CI environments, `applied_by` is overridden by the `CI_APPLIED_BY` env var (defaulting to `"ci"` when `CI=true`).

### 8. `typedb_ops.rs` — TypeDB Schema Operations

This module wraps `veracity-typedb` (Block 1) for schema-level operations.

> **CRITICAL: Transaction Type Rules**
>
> - `apply_schema_tql` and `apply_fresh_schema` use **schema transactions** (`TransactionType::Schema`) — these accept `define`/`redefine`/`undefine` only.
> - `create_schema_metadata`, `update_schema_metadata`, `read_schema_version`, `schema_metadata_exists`, and `is_database_empty` use **data transactions** (`read_transaction()` or `write_transaction()`) — these accept `match`/`insert`/`delete`.
> - TypeDB 3.x **rejects** DML (`insert`/`delete`) in schema transactions. Using the wrong transaction type is a runtime error.

> **CRITICAL: Schema Metadata is NOT User-Scoped**
>
> The `schema-metadata` entity is a global singleton — it has no `user-id` attribute. Do NOT use `QueryBuilder::for_user()` or `ScopedQuery` for any schema-metadata operations. Instead, use raw read/write transactions directly from the pool.

```rust
/// Apply a TypeQL schema statement (define/redefine/undefine) to the database.
/// Opens a SCHEMA transaction, executes the statement, commits.
/// This is for DDL only — do NOT pass insert/delete/match statements.
pub async fn apply_schema_tql(
    pool: &veracity_typedb::TypeDbPool,
    typeql: &str,
) -> Result<()>;

/// Apply the full canonical schema file and functions file to an empty database.
/// Uses SCHEMA transactions. Used by `fresh` command.
pub async fn apply_fresh_schema(
    pool: &veracity_typedb::TypeDbPool,
    schema_tql: &str,
    functions_tql: &str,
) -> Result<()>;

/// Check if the schema-metadata entity type is defined AND an instance exists.
/// Uses a DATA read transaction (not schema).
/// Returns Ok(false) if the entity type doesn't exist yet (catches TypeDB
/// "type does not exist" errors and maps them to false).
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn schema_metadata_exists(
    pool: &veracity_typedb::TypeDbPool,
) -> Result<bool>;

/// Create the schema-metadata singleton.
/// Uses a DATA write transaction (not schema) because it executes INSERT.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn create_schema_metadata(
    pool: &veracity_typedb::TypeDbPool,
    version: u32,
) -> Result<()>;

/// Update schema-metadata to the new version.
/// Uses a DATA write transaction. Matches the existing singleton,
/// deletes old version/timestamp attributes, inserts new ones.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn update_schema_metadata(
    pool: &veracity_typedb::TypeDbPool,
    version: u32,
) -> Result<()>;

/// Read the current schema-version from the schema-metadata singleton.
/// Uses a DATA read transaction.
/// Returns None if the entity type or instance does not exist yet.
/// Do NOT use QueryBuilder::for_user() — this is not user-scoped.
pub async fn read_schema_version(
    pool: &veracity_typedb::TypeDbPool,
) -> Result<Option<u32>>;

/// Verify the database is empty (no entities of any type).
/// Uses a DATA read transaction.
pub async fn is_database_empty(
    pool: &veracity_typedb::TypeDbPool,
) -> Result<bool>;
```

> **CRITICAL: TypeQL Datetime Syntax**
>
> All datetime literals in TypeQL 3.x MUST use the `datetime()` function wrapper. Bare ISO 8601 strings are NOT valid syntax.
>
> ```typeql
> # WRONG — will cause parse error
> $m has schema-applied-at 2026-03-11T04:00:00;
>
> # CORRECT
> $m has schema-applied-at datetime("2026-03-11T04:00:00");
> ```

**Example TypeQL for schema-metadata operations** (use these exact patterns):

```typeql
# schema_metadata_exists — DATA read transaction
match $m isa schema-metadata;

# create_schema_metadata — DATA write transaction
insert
  $m isa schema-metadata,
    has schema-version 1,
    has schema-applied-at datetime("2026-03-11T04:00:00");

# update_schema_metadata — DATA write transaction
match
  $m isa schema-metadata,
    has schema-version $old_v,
    has schema-applied-at $old_ts;
delete
  $m has $old_v, has $old_ts;
insert
  $m has schema-version 7,
    has schema-applied-at datetime("2026-03-11T04:00:00");

# read_schema_version — DATA read transaction
match $m isa schema-metadata, has schema-version $v;
```

### 9. `commands/apply.rs`

Apply algorithm (mirrors `docs/design/schema-migration.md` §3.3):

```
1. Ensure typedb_schema_migrations table exists (tracker.ensure_table()).
2. Discover migrations from --migrations-dir (migration::discover_migrations()).
3. Fetch applied migrations from PostgreSQL tracker.
4. Compute pending = discovered - applied (by version number).
5. If --version N is passed, limit pending to versions <= N.
6. Verify no checksum mismatches on applied migrations (iterate applied,
   find matching file on disk, compare checksums). Error on mismatch.
7. For each pending migration in ascending version order:
   a. Parse header: Safety and Data-migration fields.
   b. If Safety::Unsafe:
      - Print warning with description and reason.
      - If --confirm not set: prompt operator for 'y/N' confirmation.
      - If Data-migration field missing: return MigrateError::MissingDataMigration.
      - Log that backup should be taken; emit tracing::warn! (actual backup
        orchestration is out of scope for v1 — operator responsibility).
   c. If --dry-run: print the TypeQL content and continue to next migration.
   d. Record start time.
   e. Apply TypeQL via typedb_ops::apply_schema_tql().
   f. On success:
      - If schema-metadata entity exists: call update_schema_metadata(version).
      - If schema-metadata does not exist yet: call create_schema_metadata(version).
      - Record in PostgreSQL tracker via tracker.record_applied().
   g. On TypeDB error:
      - Print error with migration version and description.
      - Halt immediately. Do NOT attempt subsequent migrations.
      - Do NOT record in tracker.
      - Exit with non-zero status.
8. Print summary: N migrations applied, current schema version.
```

> **CRITICAL: Dynamic Schema-Metadata Detection (No Magic Numbers)**
>
> Do NOT hardcode a version number (e.g., `if version >= 7`) to decide when to create/update schema-metadata. Instead, after each successfully applied migration, dynamically check:
>
> ```
> After each migration applied successfully:
>   1. Call schema_metadata_exists()
>   2. If true → call update_schema_metadata(version)
>   3. If false → attempt create_schema_metadata(version)
>      - If error (entity type not yet defined) → log at debug level, continue
>      - The entity type will be defined by a future migration
> ```
>
> This makes the tool resilient to migration renumbering. The schema-metadata entity type is defined by one of the migrations — whichever migration defines it, the next call to `create_schema_metadata` will succeed.
>
> The `is_undo` field in the tracker records whether a migration was applied as a rollback. Forward migrations have `is_undo = false`. Undo migrations (whose filenames contain `-undo-`) have `is_undo = true`. Do NOT set `is_undo = true` for normal forward migrations.

### 10. `commands/status.rs`

```
1. Connect to PostgreSQL tracker and TypeDB.
2. Discover migration files from --migrations-dir.
3. Fetch applied migrations from tracker.
4. Compute pending migrations.
5. Read schema version from TypeDB schema-metadata (None if entity type not yet defined).
6. Read max version from PostgreSQL tracker.
7. Print formatted table:

TypeDB Schema Migration Status
Database: {database} @ {typedb_host}
Tracker:  PostgreSQL @ {pg_url}

Applied migrations:
  {version:04}  {description:<45} {applied_at}  OK
  ...

Pending migrations:
  {version:04}  {description:<45}  [{SAFE | UNSAFE — backup required}]
  ...

TypeDB schema version:     {typedb_version | "(schema-metadata not yet defined)"}
PostgreSQL tracker version: {pg_version}
Status: {CONSISTENT | INCONSISTENT — run `veracity-migrate repair`}
```

CONSISTENT means `typedb_version == pg_version`. If either is absent (no migrations applied yet) and both report 0/None, that is also CONSISTENT.

### 11. `commands/validate.rs`

The validate command applies all migrations to a throwaway TypeDB database, then verifies the resulting schema matches the canonical `veracity-schema.tql`. This is the CI-mode check.

```
1. Use --typedb-host flag if provided (allows pointing to a throwaway instance).
2. Create a temporary database named "veracity-validate-{timestamp}" on the TypeDB instance.
3. Discover all migration files and verify sequence integrity (no gaps).
4. Apply each migration in order using typedb_ops::apply_schema_tql().
   - On any failure: delete the temp database, print error, exit non-zero.
5. After all migrations applied, query TypeDB for defined type names:
   match $t type $type_label; select $type_label;
6. Load veracity-schema.tql and extract all type names defined in it
   (parse lines matching "entity X", "relation X", "attribute X" patterns).
7. Compare the two sets of type names:
   - If they match: PASSED
   - If they differ: FAIL — print which types are missing or extra, exit non-zero
8. Delete the temp database.
```

> **v1 Validation Scope**: Compare the set of defined type names only. Full textual schema comparison (attribute ownership, role definitions, etc.) is deferred to v2. The v1 check is sufficient to detect: migrations that fail to apply (step 4 errors), missing type definitions (step 7), and drift between canonical schema and migration sequence.

For CI without a running TypeDB: if TypeDB is not reachable, `validate` exits with a clear error message and exit code 2 (distinct from validation failure at code 1), so CI can distinguish "TypeDB unavailable" from "schema invalid".

### 12. `commands/fresh.rs`

Apply the full canonical schema to an empty database. This is the "from scratch" path used when initialising a new environment, as opposed to `apply` which runs the incremental migration history.

```
1. Connect to TypeDB.
2. Check if the database exists. If it does:
   a. Call typedb_ops::is_database_empty().
   b. If not empty and --force not set: return MigrateError::DatabaseNotEmpty.
   c. If --force: proceed (do not drop the database; just apply schema on top —
      TypeDB will error if types are already defined, which surfaces the conflict clearly).
3. If database does not exist: create it via the TypeDB driver.
4. Read veracity-schema.tql and veracity-functions.tql from disk.
5. Call typedb_ops::apply_fresh_schema(schema_tql, functions_tql).
6. Ensure typedb_schema_migrations table exists.
7. Record a synthetic entry in the tracker for version 0 (or skip tracker update
   if the operator will then run `apply` to bring migrations up to date).
   In practice: `fresh` is for new empty databases, not for replacing migrations.
   After `fresh`, the operator should run `apply` to bring incremental migrations
   to parity if the canonical schema differs from the migration sequence end state.
8. Print confirmation: "Full schema applied. Run `apply` to sync migration tracker."
```

### 13. Error Handling Philosophy

- All errors propagate via `Result<T, MigrateError>` up to `main()`.
- `main()` uses `anyhow::Context` for adding human-readable context to errors before printing.
- TypeDB errors that occur mid-migration are printed with the migration version, description, and the raw TypeDB error message. The operator must then diagnose and either fix the migration or use `repair`.
- Connection errors (TypeDB unreachable, PostgreSQL unreachable) are fatal before any migration work begins.
- All operations emit structured `tracing` events at appropriate levels: `tracing::info!` for normal progress, `tracing::warn!` for unsafe migration warnings, `tracing::error!` for failures.
- Exit codes: 0 = success, 1 = migration/validation failure, 2 = configuration/connection error.

## Type Definitions

```rust
// migration.rs — Core types an implementing agent must produce

pub struct MigrationFile {
    pub version: u32,
    pub description: String,
    pub path: PathBuf,
    pub content: String,
    pub checksum: String,      // SHA-256 hex digest
    pub safety: Safety,
    pub data_migration: Option<String>,
}

pub enum Safety { Safe, Unsafe }

// tracker.rs

pub struct AppliedMigration {
    pub version: u32,
    pub description: String,
    pub applied_at: chrono::DateTime<chrono::Utc>,
    pub applied_by: String,
    pub checksum: String,
    pub duration_ms: Option<i32>,
    pub is_undo: bool,
}

// config.rs

pub struct MigrateConfig {
    pub pg_url: String,
    pub typedb_host: String,
    pub typedb_database: String,
    pub migrations_dir: String,
    pub schema_file: String,
    pub functions_file: String,
}
```

## Example Usage

```bash
# Check current state
veracity-migrate status

# Apply all pending migrations (interactive confirmation for unsafe)
veracity-migrate apply

# Apply only up to migration 0005
veracity-migrate apply --version 5

# Dry run — see TypeQL without applying
veracity-migrate apply --dry-run

# CI — apply with auto-confirmation, no interactive prompt
veracity-migrate apply --confirm

# Validate all migrations against canonical schema (CI)
veracity-migrate validate --typedb-host localhost:1730

# Fresh database setup for new environment
veracity-migrate fresh

# Status check with non-default database
veracity-migrate --typedb-database veracity-staging status
```

## PostgreSQL Tracker DDL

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

This DDL is executed by `tracker::Tracker::ensure_table()` using `CREATE TABLE IF NOT EXISTS`, so it is idempotent and safe to run on every `apply` invocation.

## Acceptance Criteria

- [ ] `cargo check -p veracity-migrate` passes with no errors or warnings
- [ ] `cargo build --release -p veracity-migrate` produces `target/release/veracity-migrate`
- [ ] Root `Cargo.toml` updated: `"crates/migrate"` added to `workspace.members`
- [ ] Root `Cargo.toml` updated: `sqlx`, `clap`, `sha2`, `hex`, `tracing-subscriber`, `hostname` added to `workspace.dependencies`
- [ ] `veracity-migrate status` connects to PostgreSQL and TypeDB, prints formatted output, exits 0
- [ ] `veracity-migrate apply` with no pending migrations prints "Already up to date" and exits 0
- [ ] `veracity-migrate apply` applies a SAFE migration, records it in `typedb_schema_migrations`, and updates `schema-metadata`
- [ ] `veracity-migrate apply` halts on TypeDB error and does NOT record the failed migration in the tracker
- [ ] `veracity-migrate apply` detects a checksum mismatch on an applied migration and exits non-zero
- [ ] `veracity-migrate apply` detects a sequence gap and exits non-zero
- [ ] `veracity-migrate validate` exits 0 when all migrations apply cleanly to a fresh TypeDB database
- [ ] `veracity-migrate validate` exits non-zero when a migration file contains invalid TypeQL
- [ ] `veracity-migrate fresh` errors on a non-empty database without `--force`
- [ ] `veracity-migrate fresh` applies `veracity-schema.tql` and `veracity-functions.tql` to an empty database
- [ ] UNSAFE migration without `Data-migration:` header field causes `apply` to exit non-zero with a clear error
- [ ] `schemas/typedb/migrations/` directory created (empty, `.gitkeep` file inside)
- [ ] All public items have doc comments
- [ ] Error types use `thiserror`
- [ ] `cargo test -p veracity-migrate` passes (unit tests for `migration::discover_migrations`, `migration::checksum`, `migration::parse_migration_file` header extraction)

## Dependencies

- **Blocks this depends on**: Block 1 (`crates/typedb` / `veracity-typedb`) — must be present and compiling before this block can be implemented
- **New crates required in Cargo.toml**:
  - `clap = { version = "4", features = ["derive", "env"] }`
  - `sqlx = { version = "0.8", features = ["runtime-tokio", "postgres", "chrono", "macros"] }`
  - `sha2 = "0.10"`
  - `hex = "0.4"`
  - `tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }`
  - `hostname = "0.3"`
- **Workspace deps already available**: `tokio`, `serde`, `serde_json`, `thiserror`, `anyhow`, `tracing`, `chrono`
