## QA Review: Block 2d — Command Implementations
### Status: NEEDS_CHANGES
### Critical Issues (must fix before merge)
- None

### Warnings (should fix)
- [ ] **`apply.rs:73-110` — Missing `tracing::warn!` for unsafe migration backup warning**
  Spec explicitly says: *"Log that backup should be taken; emit tracing::warn! (actual backup orchestration is out of scope for v1 — operator responsibility)."*
  The code uses only `eprintln!("WARNING: ...")` for the unsafe migration header. A `tracing::warn!` is never emitted. In CI or any deployment that collects structured logs, this warning will be invisible. Fix: add `tracing::warn!("Migration {:04} is UNSAFE — operator must ensure backup exists before proceeding", migration.version)` after the eprintln.

- [ ] **`apply.rs:82-110` — `MissingDataMigration` check occurs before interactive prompt (spec order inverted)**
  Spec algorithm, section 7b:
  1. Print warning
  2. *If --confirm not set: prompt operator for 'y/N'*
  3. *If Data-migration field missing: return MigrateError::MissingDataMigration*

  Code order (lines 82-110):
  1. Print warning
  2. Check data_migration → error if missing ← **step 3 runs before step 2**
  3. If !confirm: prompt

  Impact: An operator running interactively against an UNSAFE migration without a `Data-migration:` header sees a bare error message without being prompted. This contradicts the spec flow. The operator should get the full warning context and prompt before we validate. Arguably this order gives better UX (don't prompt for something that will error), but it is a spec deviation.

- [ ] **`apply.rs:166-175` — `applied_count == 0` branch is reachable in dry-run; comment says "should not be reached"**
  When `--dry-run` is set, every migration hits `continue` at line 119, so `applied_count` stays at 0. After the loop the code falls into the `else` branch with the comment *"This case should not be reached since we either apply or abort"* and prints `\nNo migrations applied`. This is wrong: in a normal dry-run of N pending migrations, N TypeQL blocks are printed correctly (satisfying the acceptance criterion), but then the misleading "No migrations applied" footer appears.

  Same path is reachable when `--version N` filters all pending migrations to zero after the `is_empty()` early-return already passed.

  Fix: replace the comment + misleading message with dry-run–aware logic, e.g.:
  ```rust
  if dry_run {
      println!("\nDry run complete — {} migration(s) shown, none applied", pending.len());
  } else {
      println!("\nNo migrations applied");  // e.g. user declined all UNSAFE prompts
  }
  ```

- [ ] **`main.rs:106-113` — Exit code 2 not returned for connection errors in `apply`/`status`/`fresh`**
  Spec: *"Exit codes: 0 = success, 1 = migration/validation failure, 2 = configuration/connection error."*
  Only `validate` emits `MigrateError::TypeDbUnreachable`; the `apply`, `status`, and `fresh` commands wrap TypeDB connection failures in `MigrateError::TypeDb(...)`, which the `main.rs` handler maps to exit code 1 (the catch-all `_ => 1`). A monitoring system checking exit codes cannot distinguish "TypeDB down" from "migration failed" for these three commands. The `validate` exit-code-2 acceptance criterion is correctly met; this is the gap for the other three commands.

- [ ] **`validate.rs:87-91` — `INTERNAL_TYPES` filter may be insufficient; TypeDB built-in root types could appear as `extra`**
  The query `match $t type $type_label; select $type_label;` run against a TypeDB 3.x database after applying migrations may return built-in abstract root types (`entity`, `relation`, `attribute`, `thing`, and potentially built-in value-type names). These would not appear in `veracity-schema.tql` and would be reported as `extra` types, causing the comparison to fail. The current filter only strips `schema-metadata`, `schema-version`, `schema-applied-at`. This is uncertain without running against a live TypeDB 3.x instance, but the risk of false negatives is real.
  Recommendation: validate against a live TypeDB 3.x instance and expand `INTERNAL_TYPES` to cover whatever built-ins TypeDB 3.x injects into `match $t type $type_label;`.

### Spec Compliance

- [x] `cargo build --release -p veracity-migrate` — **MET** — `cargo check` passes; build is clean.
- [x] `status` connects + prints formatted output, exits 0 — **MET** — `status.rs` implements full output format matching spec template.
- [x] `apply` with no pending prints "Already up to date" + exits 0 — **MET** — `apply.rs:53-56`.
- [x] `apply` applies SAFE migration, records in `typedb_schema_migrations`, updates `schema-metadata` — **MET** — `apply.rs:127-150` + `typedb_ops.rs`.
- [x] `apply` halts on TypeDB error, does NOT record failed migration — **MET** — `apply.rs:152-163` returns before `tracker.record_applied()`.
- [x] `apply` detects checksum mismatch + exits non-zero — **MET** — `apply.rs:37-51`.
- [x] `apply` detects sequence gap + exits non-zero — **MET** — `migration.rs:81-89` via `discover_migrations`.
- [x] `apply --dry-run` prints TypeQL without applying — **MET** — `apply.rs:113-120` (`continue` before apply).
- [x] UNSAFE migration without `Data-migration:` header → non-zero exit — **MET** — `apply.rs:84-88` returns `MissingDataMigration`.
- [x] UNSAFE migration without `--confirm` prompts for confirmation — **MET** — `apply.rs:90-107`.
- [x] `validate` exits 0 on clean — **MET** — returns `Ok(())` on match.
- [x] `validate` exits 1 on invalid TypeQL — **MET** — `ValidationError` → exit 1 via `main.rs:109`.
- [x] `validate` exits 2 when TypeDB unreachable — **MET** — `validate.rs:58-65` sets `TypeDbUnreachable`; `main.rs:107` maps to exit 2.
- [x] `fresh` errors on non-empty DB without `--force` — **MET** — `fresh.rs:69-73`.
- [x] `fresh` applies `veracity-schema.tql` and `veracity-functions.tql` — **MET** — `fresh.rs:80-84`.
- [x] `fresh` prints "Full schema applied. Run `apply` to sync migration tracker." — **MET** — `fresh.rs:89`.
- [x] All public items have doc comments — **MET** — verified across all changed files.
- [ ] `tracing::warn!` emitted for unsafe migration backup — **NOT MET** — `apply.rs` uses only `eprintln!`.

### Architecture Notes

- **Dynamic schema-metadata detection is correct**: `typedb_ops::schema_metadata_exists` + graceful `debug`-level log on create failure correctly implements the "no magic version numbers" requirement from the spec.
- **`is_undo = false` hardcoded in `tracker.record_applied()`**: Correctly set. Forward migrations are never undo.
- **Multi-tenancy**: Schema operations correctly bypass `QueryBuilder::for_user()` — schema-metadata is a global singleton, not user-scoped. This is correct and matches the spec note.
- **`validate.rs` host override path duplicates `make_typedb_config` logic**: The manual `split(':')` parsing in `validate.rs:34-57` is duplicated from `config.rs::make_typedb_config`. This is harmless but creates a maintenance surface; the `else` branch that calls `config.make_typedb_config(Some(&db_name))` already handles the non-override case cleanly.
- **`fresh.rs` creates a raw `TypeDBDriver`**: This is correct and necessary — `TypeDbPool::connect` requires the database to exist, so the raw driver is needed for database creation. Subsequent pool connection to the newly-created database is correct.
- **`unwrap()` calls are test-only**: All `unwrap()` calls are inside `#[test]` functions. Production paths use `?` propagation throughout. ✓
- **TypeDB 3.x query syntax**: `isa`, `has`, `match/delete/insert`, `datetime("...")` wrappers, `match $t type $type_label; select $type_label;` — all correct TypeDB 3.x syntax. No 2.x `sub entity` patterns. ✓
- **Credentials from env vars only**: No hardcoded credentials. `config.rs` reads `TYPEDB_USERNAME`/`TYPEDB_PASSWORD` with safe defaults. ✓
