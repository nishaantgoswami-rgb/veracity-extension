# Block 2d: Command Implementations (`commands/apply.rs`, `status.rs`, `validate.rs`, `fresh.rs`)

## Overview

Implement the four CLI command handlers that wire together the modules from blocks 2a-2c. Each command lives in its own file under `crates/migrate/src/commands/`. These are the user-facing entry points invoked by `main.rs` via clap dispatch. This sub-task replaces the stub implementations from block 2a with full logic.

## Prerequisites

- Block 2a complete: crate scaffolding, `config.rs`, `error.rs`, `migration.rs` all compile.
- Block 2b complete: `tracker.rs` compiles and provides `Tracker`, `AppliedMigration`.
- Block 2c complete: `typedb_ops.rs` compiles and provides all TypeDB operation functions.

## Files to Create / Replace

```
crates/migrate/src/commands/apply.rs      — replace stub from 2a
crates/migrate/src/commands/status.rs     — replace stub from 2a
crates/migrate/src/commands/validate.rs   — replace stub from 2a
crates/migrate/src/commands/fresh.rs      — replace stub from 2a
```

## Files to Modify

```
crates/migrate/src/main.rs   — update command dispatch to call real implementations
```

## Implementation Details

### 1. `commands/apply.rs` — Apply Pending Migrations

This is the most complex command. The algorithm (from the design doc):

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

**Function signature:**
```rust
pub async fn run(
    config: &MigrateConfig,
    version: Option<u32>,
    dry_run: bool,
    confirm: bool,
) -> crate::error::Result<()>;
```

#### CRITICAL: Dynamic Schema-Metadata Detection (No Magic Numbers)

Do NOT hardcode a version number (e.g., `if version >= 7`) to decide when to create/update schema-metadata. Instead, after each successfully applied migration, dynamically check:

```
After each migration applied successfully:
  1. Call schema_metadata_exists()
  2. If true -> call update_schema_metadata(version)
  3. If false -> attempt create_schema_metadata(version)
     - If error (entity type not yet defined) -> log at debug level, continue
     - The entity type will be defined by a future migration
```

This makes the tool resilient to migration renumbering. The `schema-metadata` entity type is defined by one of the migrations — whichever migration defines it, the next call to `create_schema_metadata` will succeed.

#### CRITICAL: `is_undo` Field Handling

The `is_undo` field in the tracker records whether a migration was applied as a rollback. Forward migrations have `is_undo = false`. Undo migrations (whose filenames contain `-undo-`) have `is_undo = true`. Do NOT set `is_undo = true` for normal forward migrations.

#### Interactive Confirmation for Unsafe Migrations

When `--confirm` is NOT set and a migration is `Safety::Unsafe`:
1. Print to stderr: `WARNING: Migration {version:04} ({description}) is UNSAFE`
2. Print the `Reason:` from the header.
3. Prompt: `Apply this migration? [y/N]: `
4. Read one line from stdin. Accept only `y` or `Y`. Anything else aborts.
5. In CI (where `--confirm` IS set), skip the prompt entirely.

### 2. `commands/status.rs` — Show Migration State

```
1. Connect to PostgreSQL tracker and TypeDB.
2. Discover migration files from --migrations-dir.
3. Fetch applied migrations from tracker.
4. Compute pending migrations.
5. Read schema version from TypeDB schema-metadata (None if entity type not yet defined).
6. Read max version from PostgreSQL tracker.
7. Print formatted table.
```

**Output format:**
```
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

**Function signature:**
```rust
pub async fn run(config: &MigrateConfig) -> crate::error::Result<()>;
```

### 3. `commands/validate.rs` — CI Schema Validation

The validate command applies all migrations to a throwaway TypeDB database, then verifies the resulting schema matches the canonical `veracity-schema.tql`.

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

**v1 Validation Scope**: Compare the set of defined type names only. Full textual schema comparison (attribute ownership, role definitions, etc.) is deferred to v2.

**Exit codes:**
- 0 = validation passed
- 1 = validation failed (schema mismatch or migration error)
- 2 = TypeDB unreachable (so CI can distinguish "unavailable" from "invalid")

**Function signature:**
```rust
pub async fn run(
    config: &MigrateConfig,
    typedb_host_override: Option<&str>,
) -> crate::error::Result<()>;
```

### 4. `commands/fresh.rs` — Full Schema to Empty Database

Apply the full canonical schema to an empty database. This is the "from scratch" path for new environments.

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

**Function signature:**
```rust
pub async fn run(
    config: &MigrateConfig,
    force: bool,
) -> crate::error::Result<()>;
```

### 5. `main.rs` — Command Dispatch Update

Update the `main()` function to wire CLI arguments to the real command implementations:

```rust
match cli.command {
    Command::Status => commands::status::run(&config).await?,
    Command::Apply { version, dry_run, confirm } => {
        commands::apply::run(&config, version, dry_run, confirm).await?
    }
    Command::Validate { typedb_host } => {
        commands::validate::run(&config, typedb_host.as_deref()).await?
    }
    Command::Fresh { force } => {
        commands::fresh::run(&config, force).await?
    }
}
```

## Error Handling

- All errors propagate via `Result<T, MigrateError>` up to `main()`.
- `main()` uses `anyhow::Context` for adding human-readable context before printing.
- TypeDB errors mid-migration are printed with the migration version, description, and raw TypeDB error.
- Connection errors (TypeDB unreachable, PostgreSQL unreachable) are fatal before any migration work begins.
- All operations emit structured `tracing` events: `tracing::info!` for progress, `tracing::warn!` for unsafe warnings, `tracing::error!` for failures.
- Exit codes: 0 = success, 1 = migration/validation failure, 2 = configuration/connection error.

## Acceptance Criteria

- [ ] `cargo build --release -p veracity-migrate` produces `target/release/veracity-migrate`
- [ ] `veracity-migrate status` connects to PostgreSQL and TypeDB, prints formatted output, exits 0
- [ ] `veracity-migrate apply` with no pending migrations prints "Already up to date" and exits 0
- [ ] `veracity-migrate apply` applies a SAFE migration, records it in `typedb_schema_migrations`, and updates `schema-metadata`
- [ ] `veracity-migrate apply` halts on TypeDB error and does NOT record the failed migration in the tracker
- [ ] `veracity-migrate apply` detects a checksum mismatch on an applied migration and exits non-zero
- [ ] `veracity-migrate apply` detects a sequence gap and exits non-zero
- [ ] `veracity-migrate apply --dry-run` prints TypeQL without applying
- [ ] UNSAFE migration without `Data-migration:` header field causes `apply` to exit non-zero with a clear error
- [ ] UNSAFE migration without `--confirm` prompts for interactive confirmation
- [ ] `veracity-migrate validate` exits 0 when all migrations apply cleanly
- [ ] `veracity-migrate validate` exits 1 when a migration contains invalid TypeQL
- [ ] `veracity-migrate validate` exits 2 when TypeDB is unreachable
- [ ] `veracity-migrate fresh` errors on a non-empty database without `--force`
- [ ] `veracity-migrate fresh` applies `veracity-schema.tql` and `veracity-functions.tql` to an empty database
- [ ] `veracity-migrate fresh` prints confirmation message directing operator to run `apply`
- [ ] All public items have doc comments
