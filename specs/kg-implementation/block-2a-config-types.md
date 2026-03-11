# Block 2a: Crate Scaffolding, Config, Error Types, and Migration Parser

## Overview

Set up the `crates/migrate` crate with its `Cargo.toml`, CLI entry point, configuration loading, error types, and migration file discovery/parsing. This sub-task creates the foundation that all other Block 2 sub-tasks depend on. It involves **zero** TypeDB or PostgreSQL interaction at runtime — only file I/O, parsing, and struct definitions.

## References

- Existing config pattern to follow: `crates/api/src/config.rs`
- Root workspace: `Cargo.toml` (workspace root)
- Block 1 crate (dependency): `crates/typedb/`

## Files to Create

```
crates/migrate/
├── Cargo.toml
└── src/
    ├── main.rs          — CLI entry point, clap setup, command dispatch stubs
    ├── config.rs        — MigrateConfig loaded from env vars + CLI flags
    ├── error.rs         — MigrateError enum (all variants)
    ├── migration.rs     — Migration file discovery, parsing, checksums
    └── commands/
        └── mod.rs       — Re-exports (stub functions for apply/status/validate/fresh)

schemas/typedb/migrations/
    .gitkeep             — Empty directory placeholder
```

## Files to Modify

- `Cargo.toml` (workspace root):
  - Add `"crates/migrate"` to `workspace.members`
  - Add these to `[workspace.dependencies]`:
    ```toml
    sqlx = { version = "0.8", features = ["runtime-tokio", "postgres", "chrono", "macros"] }
    clap = { version = "4", features = ["derive", "env"] }
    sha2 = "0.10"
    hex = "0.4"
    tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }
    hostname = "0.3"
    ```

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

### 2. `error.rs`

Implement the full error enum. All variants are defined now so that downstream sub-tasks can use them without modifying this file.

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

### 3. `config.rs`

Follow the `from_env()` pattern from `crates/api/src/config.rs`. Config is loaded from environment variables, with CLI flags taking precedence. The full priority order is: CLI flag > environment variable > hardcoded default.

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

Env vars:
- `DATABASE_URL` — required for PostgreSQL tracker access
- `TYPEDB_HOST` — TypeDB address (default: `localhost:1729`)
- `TYPEDB_DATABASE` — database name (default: `veracity`)
- `MIGRATIONS_DIR` — override migrations path

### 4. `main.rs` — CLI Entry Point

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

`main()` initialises `tracing-subscriber` (respecting `RUST_LOG`), parses the CLI, builds `MigrateConfig`, and dispatches to the appropriate command handler. All commands are `async` and run under `#[tokio::main]`.

For this sub-task, command handlers are stubs that print "not yet implemented" and return `Ok(())`. They will be implemented in sub-tasks 2b-2d.

### 5. `migration.rs` — Migration Discovery and Parsing

Migration files live in `schemas/typedb/migrations/` and follow the naming pattern:

```
NNNN-description.tql
```

- `NNNN` — zero-padded 4-digit integer, sequential, never reused. The tool halts if sequence gaps are detected.
- `description` — kebab-case human-readable label, used only for display.
- `.tql` — TypeQL source file.

Every migration file must begin with a structured comment header:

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

```rust
use std::path::{Path, PathBuf};
use crate::error::{MigrateError, Result};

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
1. Read all `.tql` files from the directory that match `NNNN-*.tql` (ignoring undo files — filenames containing `-undo-`).
2. Sort them numerically by version.
3. Verify there are no gaps in the sequence (1, 2, 3 ... N with no skips). Return `MigrateError::SequenceGap` if a gap is found.
4. Return the sorted list.

`parse_migration_file` reads the header comment block (lines starting with `# `) and extracts `Safety:`, `Data-migration:`, and `Rollback:` fields. If `Safety:` is not present, default to `Safe` but emit a `tracing::warn!`.

### 6. `commands/mod.rs`

Create stub functions for the four commands. Each should have the correct signature but only contain `todo!()` or a placeholder print. The actual implementations come in sub-task 2d.

```rust
pub mod apply;
pub mod status;
pub mod validate;
pub mod fresh;
```

Create the corresponding stub files (`apply.rs`, `status.rs`, `validate.rs`, `fresh.rs`) with placeholder `pub async fn run(...) -> crate::error::Result<()>` functions.

## Unit Tests Required

Write unit tests in `migration.rs` for:
- `checksum()` — known input produces expected SHA-256 hex digest
- `parse_migration_file()` — correctly extracts Safety, Data-migration from header
- `parse_migration_file()` — defaults to Safety::Safe with warning when header missing
- `discover_migrations()` — returns files sorted by version
- `discover_migrations()` — returns `SequenceGap` error when gap exists

Use `tempdir` or `std::env::temp_dir()` to create test migration files on disk.

## Acceptance Criteria

- [ ] `cargo check -p veracity-migrate` passes with no errors or warnings
- [ ] Root `Cargo.toml` updated: `"crates/migrate"` added to `workspace.members`
- [ ] Root `Cargo.toml` updated: `sqlx`, `clap`, `sha2`, `hex`, `tracing-subscriber`, `hostname` added to `workspace.dependencies`
- [ ] `schemas/typedb/migrations/` directory created with `.gitkeep`
- [ ] `veracity-migrate --help` prints CLI usage (all subcommands listed)
- [ ] `cargo test -p veracity-migrate` passes — unit tests for `migration::discover_migrations`, `migration::checksum`, `migration::parse_migration_file`
- [ ] All public items have doc comments
- [ ] Error types use `thiserror`
