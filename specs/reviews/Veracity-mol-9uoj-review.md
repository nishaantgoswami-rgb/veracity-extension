## Review: Block 2 — Schema Deployment CLI (`crates/migrate`)

### Status: NEEDS_CHANGES

Branch: `kg/Veracity-mol-9uoj`
Spec: `specs/kg-implementation/block-2-schema-cli.md`
Review date: 2026-03-11

---

### Critical Issues (must fix)

- [ ] **`schema-metadata` entity type not in schema — runtime failure on every metadata call**
  `crates/migrate/src/typedb_ops.rs:49–79` — `create_schema_metadata`, `update_schema_metadata`, and `schema_metadata_exists` all reference a `schema-metadata` entity type with `schema-version` and `schema-applied-at` attributes. None of these are defined in `schemas/typedb/veracity-schema.tql`. Migration 0007 that would define them does not exist yet in `schemas/typedb/migrations/`. Worse, `schema_metadata_exists` is called unconditionally before the migration loop in `apply.rs:89` — if the entity type is undefined, this query will error (not return false), causing the entire `apply` command to fail on a fresh database before a single migration is applied.
  **Fix:** Add error handling around `schema_metadata_exists` that maps a TypeDB "type not found" error to `false`, and create the migration 0007 file that defines these types.

- [ ] **`create_schema_metadata` and `update_schema_metadata` use schema transaction for DML — TypeDB will reject `insert`/`match-delete-insert` in a DDL transaction**
  `crates/migrate/src/typedb_ops.rs:58–79` — Both functions call `apply_schema_tql`, which opens a `TransactionType::Schema` transaction and calls `execute_schema`. TypeDB 3.x schema transactions only accept `define`/`redefine`/`undefine`. Passing `insert` or `match/delete/insert` statements through `execute_schema` will be rejected by TypeDB at runtime.
  **Fix:** Change both functions to use a write transaction (`pool.write_transaction()`) and issue the DML through `tx.execute(...)`.

- [ ] **`schema_metadata_exists` and `read_schema_version` inject a hardcoded fake UUID via `QueryBuilder::for_user` — will error if `schema-metadata` doesn't own `user-id`**
  `crates/migrate/src/typedb_ops.rs:41–44, 87–88` — Both functions pass `"00000000-0000-0000-0000-000000000001"` to `QueryBuilder::for_user(...)`. The `schema-metadata` singleton has no `user-id` attribute, so the injected `$uid == "..."` pattern has no binding in the query and TypeDB will reject it. The spec explicitly states these operations use `SchemaQuery` (not `ScopedQuery`), as schema operations are not user-scoped.
  **Fix:** Drop `QueryBuilder::for_user(...)`. Issue `match $m isa schema-metadata;` directly through a raw read transaction without user-id injection.

- [ ] **`is_undo` stored as `migration.safety == Safety::Unsafe` — incorrect semantics**
  `crates/migrate/src/tracker.rs:95` — `is_undo` tracks whether a migration was applied as a rollback, not whether it is unsafe. For forward applies it must always be `false`. Every unsafe forward migration is currently recorded as an undo in the audit log.
  **Fix:** Change the bind to `.bind(false)`.

- [ ] **`schema_metadata_exists` captured once before migration loop — `create_schema_metadata` called for all migrations after 0007, inserting singleton multiple times**
  `crates/migrate/src/commands/apply.rs:89, 147–153` — The boolean is computed once before the loop. After migration 0007 defines the entity type, the stale `false` causes `create_schema_metadata` (gated by `migration.version >= 7`) to fire for every subsequent migration, attempting to insert the singleton repeatedly. The hardcoded `>= 7` magic number also ties the tool to internal migration numbering.
  **Fix:** Re-check `schema_metadata_exists` after each migration application (at minimum after the schema-defining migration), or remove the version-number heuristic.

---

### Warnings (should fix)

- [ ] **`is_database_empty` uses `QueryBuilder::for_user` with fake UUID — incorrectly filters to sentinel user's entities only**
  `crates/migrate/src/typedb_ops.rs:107–110` — `$e isa entity` wrapped in `QueryBuilder::for_user("00000000-...")` injects a user-id filter with no binding in the pattern. The function will incorrectly report the database empty even when other users' entities are present.
  **Fix:** Use a raw read transaction and issue `match $e isa entity;` directly without user-id injection.

- [ ] **`validate.rs` calls `std::process::exit` inside async function — bypasses `Result` propagation and resource cleanup**
  `crates/migrate/src/commands/validate.rs:63–67, 84–86` — Spec §13 requires all errors propagate via `Result<T, MigrateError>` to `main()`. `exit()` inside an async function skips `Drop` on open connections and prevents structured error logging. All other commands (`apply`, `status`, `fresh`) correctly return `Err(...)`.
  **Fix:** Return `Err(MigrateError::...)` variants; handle exit codes in `main()`.

- [ ] **`crates/migrate/Cargo.toml` — workspace dependencies duplicated inline with version strings instead of `{ workspace = true }`**
  `crates/migrate/Cargo.toml:14–36` — `clap`, `sqlx`, `sha2`, `hex`, `tracing-subscriber`, `hostname`, and `regex` are all in the workspace manifest but specified inline, defeating workspace version pinning.
  **Fix:** Use `{ workspace = true }` for all dependencies already in `[workspace.dependencies]`.

- [ ] **`hostname` crate version mismatch with spec — spec requires `"0.3"`, both `Cargo.toml` files use `"0.4"`**
  `crates/migrate/Cargo.toml:34`, root `Cargo.toml` — If the upgrade to 0.4 was intentional, update the spec to match; otherwise revert to 0.3.

- [ ] **`duration_ms` type mismatch — bound as `i64` but DDL column is `INTEGER` (32-bit)**
  `crates/migrate/src/tracker.rs:94` — Cast chain `u64 → i64 → PostgreSQL INTEGER → i32` contains two silent truncations. PostgreSQL may reject a `BIGINT` value for an `INTEGER` column via sqlx.
  **Fix:** Store as `BIGINT` in DDL, or cast to `i32` with overflow protection to match existing DDL.

---

### Notes (optional improvements)

- `migration.rs:82–86` — `MigrateError::FileNotFound` is returned for files that exist but don't match the naming pattern. Message "Migration file not found: /path/to/existing-file.tql" is misleading. A dedicated `InvalidFilename` variant would be clearer.

- `main.rs:105–114` — Spec §13 requires exit code 2 for configuration/connection errors vs exit code 1 for migration failures. `main()` only emits 0 or 1. CI cannot distinguish "TypeDB unavailable" from "schema invalid."

- `error.rs:6`, `tracker.rs:103, 114, 160` — `#[allow(dead_code)]` suppresses compiler warnings on unused variants/methods. Replace by using or removing those items before merge.

- `fresh.rs` — one warning-level log uses `println!` instead of `tracing::warn!`. Spec §13 requires structured tracing events throughout.

---

### What is Correct

- Error types in `error.rs` use `thiserror` and match the spec.
- PostgreSQL DDL in `tracker::ensure_table` matches spec DDL exactly.
- All SQL queries use parameterized binds — no string interpolation.
- `migration.rs` correctly detects sequence gaps, sorts by version, skips undo files, and computes SHA-256 checksums.
- Unit tests for checksum, gap detection, and header parsing are present and correct.
- `apply` command correctly halts on failure and does not record a failed migration.
- `MigrateConfig::from_env` makes `DATABASE_URL` required and other fields optional with defaults.
- `get_hostname` correctly checks `CI`/`CI_APPLIED_BY` env vars.
- `schemas/typedb/migrations/.gitkeep` present as required.
- Root `Cargo.toml` correctly includes `"crates/migrate"` in workspace members.
