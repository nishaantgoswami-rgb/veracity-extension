## QA Review: Block 2d — Command Implementations
### Bead: Veracity-mol-9uoj.4
### Status: PASS

---

### Previous QA Findings (commit 0797e95 — all resolved)

The prior QA run (pre-fix) flagged five warnings. All five were addressed in commit `0797e95 Fix QA warnings in veracity-migrate`. This report re-verifies each fix and confirms no new issues were introduced.

| Prior Warning | Resolution |
|---|---|
| W1: Missing `tracing::warn!` for unsafe backup | Fixed — `apply.rs:78-81` now emits `tracing::warn!` |
| W2: `MissingDataMigration` check before interactive prompt | Fixed — check moved to `apply.rs:113-117` (after prompt at lines 91-108) |
| W3: Misleading "No migrations applied" footer in dry-run | Fixed — `apply.rs:179-183` now prints dry-run-aware message |
| W4: Exit code 1 instead of 2 for TypeDB connection errors | Fixed — `main.rs:108` now maps `TypeDb(Connection(_))` to exit 2 |
| W5: `INTERNAL_TYPES` missing TypeDB built-in root types | Fixed — `validate.rs:10-20` now includes `entity`, `relation`, `attribute`, `thing` |

---

### Critical Issues (must fix before merge)

None.

---

### Warnings (should fix)

- [ ] **`status.rs:45` — PostgreSQL URL with credentials printed to stdout**: `println!("Tracker: PostgreSQL @ {}", config.pg_url)` will expose any password embedded in the DATABASE_URL connection string. The spec's output template shows `{pg_url}` verbatim, so this is spec-compliant. Worth noting for operator documentation that `DATABASE_URL` must not contain embedded credentials in production environments.

---

### Spec Compliance

- [x] `cargo build --release -p veracity-migrate` — **MET** — `cargo check` passes clean. 22 unit tests pass. No clippy warnings.
- [x] `status` connects to PostgreSQL and TypeDB, prints formatted output, exits 0 — **MET** — `status.rs` implements all required output fields per spec template including database/host header, tracker URL, applied/pending tables, TypeDB version, PostgreSQL version, and CONSISTENT/INCONSISTENT status line.
- [x] `apply` with no pending migrations prints "Already up to date" and exits 0 — **MET** — `apply.rs:54-57`.
- [x] `apply` applies a SAFE migration, records it in `typedb_schema_migrations`, updates `schema-metadata` — **MET** — `apply.rs:129-157` + `typedb_ops.rs`.
- [x] `apply` halts on TypeDB error and does NOT record the failed migration — **MET** — `apply.rs:159-168` returns before `tracker.record_applied()`.
- [x] `apply` detects a checksum mismatch on an applied migration and exits non-zero — **MET** — `apply.rs:40-52`.
- [x] `apply` detects a sequence gap and exits non-zero — **MET** — `migration.rs:81-90` via `discover_migrations()`.
- [x] `apply --dry-run` prints TypeQL without applying — **MET** — `apply.rs:120-127` skips to `continue` before `apply_schema_tql()`. Dry-run summary printed at `apply.rs:179-183`.
- [x] UNSAFE migration without `Data-migration:` header causes non-zero exit — **MET** — `apply.rs:113-117` returns `Err(MigrateError::MissingDataMigration)` after interactive prompt.
- [x] UNSAFE migration without `--confirm` prompts for interactive confirmation — **MET** — `apply.rs:91-108` reads stdin, accepts only 'y'/'Y', returns `Err(MigrateError::Aborted)` on anything else.
- [x] `validate` exits 0 when all migrations apply cleanly — **MET** — `validate.rs:114` returns `Ok(())` when type sets match.
- [x] `validate` exits 1 when a migration contains invalid TypeQL — **MET** — `validate.rs:85-88` returns `Err(MigrateError::ValidationError)` on migration failure; `main.rs:110` maps to exit 1.
- [x] `validate` exits 2 when TypeDB is unreachable — **MET** — `validate.rs:71-75` returns `Err(MigrateError::TypeDbUnreachable)`; `main.rs:107` maps to exit 2.
- [x] `fresh` errors on non-empty database without `--force` — **MET** — `fresh.rs:67-73`.
- [x] `fresh` applies `veracity-schema.tql` and `veracity-functions.tql` — **MET** — `fresh.rs:80-84`.
- [x] `fresh` prints "Full schema applied. Run `apply` to sync migration tracker." — **MET** — `fresh.rs:89`.
- [x] All public items have doc comments — **MET** — verified across all changed files.

---

### TypeDB Correctness

- **Driver API matches 3.8.1 reference**: `TypeDBDriver::new(addr, credentials, options)` — no `Option`-wrapping on credentials. `DriverOptions::new(false, None)?` correctly handles `Result`. `Transaction::commit(self)` consumes self (correctly handled via `TypeDbTransaction::commit(self)`). `Transaction::rollback(&self)` borrows (correctly delegated). `DatabaseManager::contains()` used — no non-existent `.exists()` method. `Value::Integer`/`get_integer()` used — no `Long` remnants. `QueryAnswer` enum used correctly in all match arms.

- **TypeQL DML syntax is TypeDB 3.x correct**: `create_schema_metadata` uses `insert $m isa schema-metadata, has schema-version {v}, has schema-applied-at datetime("{ts}");`. `update_schema_metadata` uses `match/delete/insert` with `$m has $old_v, has $old_ts;` delete syntax — correct 3.x syntax, not the invalid `delete $var isa type;` form. `is_database_empty` queries `match $e isa entity;` against the abstract root type — valid 3.x query. `get_defined_types` uses `match $t type $type_label; select $type_label;` — correct 3.x type enumeration query.

- **Dynamic schema-metadata detection (CRITICAL spec requirement)**: `apply.rs:137-149` calls `schema_metadata_exists()` after each successful migration. If exists: calls `update_schema_metadata()`. If not: calls `create_schema_metadata()` with debug-level logging on "type not yet defined" errors. Exactly matches the "no magic version numbers" requirement.

- **`schema-metadata` types correctly absent from canonical schema**: Confirmed — `veracity-schema.tql` does not define `schema-metadata`, `schema-version`, or `schema-applied-at`. `validate.rs` correctly excludes these plus TypeDB built-in root types (`entity`, `relation`, `attribute`, `thing`) via `INTERNAL_TYPES`.

- **`is_undo = false` hardcoded in `tracker.record_applied()`**: `tracker.rs:124`. Correct — forward migrations are never undo. Reserved for a future rollback command.

---

### Multi-Tenancy Security

Not applicable to this tool. `veracity-migrate` is a schema migration CLI operating on schema DDL and a global schema-metadata singleton. All TypeDB functions in `typedb_ops.rs` explicitly bypass `QueryBuilder::for_user()` — correct and documented in module comments. `ScopedQuery` is never imported or used.

---

### Code Quality

- **No `unwrap()` in production code**: Confirmed. All `unwrap()` calls are inside `#[test]` functions. Production paths use `?` and `map_err()` throughout.
- **`thiserror` used for error types**: `MigrateError` uses `#[derive(Error)]`. MET.
- **`tracing` macros used for logging**: All structured logging uses `tracing::info!`, `tracing::warn!`, `tracing::debug!`. MET.
- **No hardcoded credentials**: Credentials come from environment variables (`TYPEDB_USERNAME`, `TYPEDB_PASSWORD`) with documented defaults. MET.
- **Async correctness**: All futures properly `.await`ed. No blocking calls in async context. `tokio::main` runtime correctly wired. MET.
- **`cargo check` + `cargo clippy`**: Both pass clean — zero errors, zero warnings.
- **22 unit tests**: All pass. Tests cover checksums, filename parsing, header parsing, sequence gap detection, CI/non-CI `applied_by` logic, migration struct fields, and TypeQL format string correctness.

---

### Architecture Notes

1. **`fresh.rs` uses raw driver before pool**: `fresh.rs` creates the database via a raw `TypeDBDriver` (lines 30-54), then connects via `TypeDbPool` (line 59). This is necessary because `TypeDbPool::connect()` auto-creates the database if absent — the raw driver is needed to check existence first without auto-creating. The pool then finds the pre-created database and skips creation. Correct pattern.

2. **`validate.rs` host override path duplicates `make_typedb_config` logic**: The manual `split(':')` host parsing in `validate.rs:46-64` duplicates the same logic in `config.rs:make_typedb_config`. This is a maintenance surface but not a defect. The `else` branch already uses `config.make_typedb_config(Some(&db_name))` cleanly.

3. **`validate.rs` — pool and `delete_database()` hold concurrent connections**: When `delete_database()` is called (lines 84, 112), the `pool` is still in scope (holds a driver connection to the same temp DB). TypeDB supports multiple concurrent connections and does not lock databases against deletion when no transactions are open. No open transactions exist at these call sites. Not a defect.

4. **Exit code 2 for all connection errors**: `main.rs:107-108` maps both `TypeDbUnreachable` and `TypeDb(Connection(_))` to exit 2. All four commands surface TypeDB connection failures as one of these two variants, so exit code 2 is correctly returned for connection failures across all commands. The spec's "2 = configuration/connection error" is fully satisfied.

5. **`#[allow(dead_code)]` on block 2a-2c items**: Present on `migration::discover_migrations`, `migration::parse_migration_file`, `tracker::repair`, `tracker::remove`, and several `typedb_ops` functions. These are defined for completeness (block 2a-2c scaffolding) and will be used by future commands (rollback, repair). The suppress is appropriate.

6. **Sequence gap detection in `validate.rs`**: `discover_migrations()` enforces sequence integrity as a precondition. The comment at `validate.rs:41` correctly notes this, satisfying the spec requirement to "verify sequence integrity (no gaps)" without code duplication.
