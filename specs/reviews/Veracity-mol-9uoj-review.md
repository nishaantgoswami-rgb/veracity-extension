## Review: Block 2 — Schema Deployment CLI

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **[C-1] `create_schema_metadata` / `update_schema_metadata` use schema transaction for DML** — `apply_schema_tql` opens a schema transaction and calls `tx.execute_schema()`, but `insert` and `match/delete/insert` are write operations. TypeDB 3.x rejects DML inside schema transactions. These functions must use a write transaction instead. (`crates/migrate/src/typedb_ops.rs:49–80`)

- [ ] **[C-2] `schema_metadata_exists` / `read_schema_version` inject `$uid` into queries on `schema-metadata`** — `QueryBuilder::for_user(...)` injects `$uid == "...";` into every query, but `schema-metadata` has no `user-id` attribute (confirmed by planned migration 0007 schema). TypeDB will reject queries with unbound `$uid`. These functions must bypass `QueryBuilder` and use raw TypeQL or a system-level query path. (`crates/migrate/src/typedb_ops.rs:41,87`)

- [ ] **[C-3] `schema_metadata_exists` captured once before loop — `create_schema_metadata` called for all migrations after 0007** — The boolean is computed once at line 89 of `apply.rs`, so after migration 0007 defines the type, the stale `false` causes `create_schema_metadata` (gated by `migration.version >= 7`) to fire for every subsequent migration, attempting to insert the singleton multiple times. Must re-check `schema_metadata_exists` per migration iteration. (`crates/migrate/src/commands/apply.rs:89,147–153`)

- [ ] **[C-4] `is_undo` stored as `migration.safety == Safety::Unsafe` — incorrect semantics** — The `is_undo` column tracks whether a migration was applied as a rollback, not whether it is unsafe. For forward applies, this must always be `false`. Currently every unsafe forward migration is recorded as an undo in the tracker. (`crates/migrate/src/tracker.rs:95`)

- [ ] **[C-5] `duration_ms` bound as `i64` but DDL column is `INTEGER` (32-bit)** — `sqlx` will attempt to send a `BIGINT` to an `INTEGER` column, which PostgreSQL may reject. Cast to `i32` with overflow protection to match the DDL. `AppliedMigrationRow.duration_ms` should also be `Option<i32>` not `Option<i64>`. (`crates/migrate/src/tracker.rs:94`)

---

### Warnings (should fix)

- [ ] **[W-1] Read transactions never rolled back** — `schema_metadata_exists`, `read_schema_version`, and `is_database_empty` all acquire a read transaction but drop it without calling `tx.rollback().await?`. Dropping silently may leave server-side sessions open in TypeDB 3.x. (`crates/migrate/src/typedb_ops.rs:38–46,84,103`)

- [ ] **[W-2] `validate.rs` calls `std::process::exit()` mid-function instead of returning `Result`** — Bypasses async cleanup (pool teardown, DB connections) and makes the command untestable. The spec (§13) states all errors propagate via `Result<T, MigrateError>` to `main()` which handles exit codes. (`crates/migrate/src/commands/validate.rs:62–68,81–86`)

- [ ] **[W-3] New dependencies in `crates/migrate/Cargo.toml` not using `workspace = true`** — `clap`, `sqlx`, `sha2`, `hex`, `tracing-subscriber`, `hostname`, `regex` are pinned inline instead of referencing workspace versions. Inconsistent with the pattern used for `tokio`, `serde`, `thiserror` in the same file. (`crates/migrate/Cargo.toml:14–37`)

- [ ] **[W-4] `fresh.rs` uses `println!` for missing functions file warning** — The spec (§13) requires structured `tracing` events. Should be `tracing::warn!()`. (`crates/migrate/src/commands/fresh.rs:72–81`)

- [ ] **[W-5] `discover_migrations` returns `MigrateError::FileNotFound` for unparseable filenames** — File was found; the error is an invalid name. A dedicated `MigrateError::InvalidFilename { path: String }` variant would give clearer operator messaging. (`crates/migrate/src/migration.rs:81–86`)

---

### Notes (optional improvements)

- Workspace deps for `clap`, `sqlx`, `sha2`, `hex`, `tracing-subscriber`, `hostname` correctly added to root `Cargo.toml`.
- `schemas/typedb/migrations/.gitkeep` present — directory created as required.
- Checksum and parse unit tests are present and cover critical parsing paths. Good.
- `parse_migration_file` is private but spec declares it `pub` — blocks direct unit testing. Consider making it `pub(crate)` at minimum.
- `#[allow(dead_code)]` on `MigrateError` enum (`error.rs:6`) is broad; prefer annotating only specific unused variants.
- `validate` command hash comparison noted as `(not yet implemented in v1)` — acceptable per spec scope, but the placeholder `println!` should use `tracing::info!`.
- `hostname = "0.4"` used; spec references `"0.3"`. Newer version is likely fine but worth flagging for traceability.

---

### Summary

5 critical issues block correctness:
1. Schema transaction used for DML (C-1) — will be rejected by TypeDB
2. User-id injection on system entity with no user-id (C-2) — will cause query errors
3. Singleton `create_schema_metadata` called repeatedly after migration 0007 (C-3) — corrupts singleton
4. `is_undo` assigned wrong value for all unsafe migrations (C-4) — corrupts audit log
5. `duration_ms` type mismatch between Rust and PostgreSQL DDL (C-5) — potential runtime error

Review date: 2026-03-11
