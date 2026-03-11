## Review: Block 2 — Schema Deployment CLI (`crates/migrate`)

### Status: NEEDS_CHANGES

Branch: `kg/Veracity-mol-9uoj`
Spec: `specs/kg-implementation/block-2-schema-cli.md`
Review date: 2026-03-11 (cycle 3 — post "round 2" fixes)

---

### Critical Issues (must fix)

- [ ] **TypeQL delete syntax uses wrong `of` keyword — will produce runtime errors**
  `crates/migrate/src/typedb_ops.rs:81`

  The `update_schema_metadata` function generates:
  ```
  delete
    $v of $m;
    $t of $m;
  ```
  TypeDB 3.x delete syntax for removing an attribute from an entity is `$m has $v;`. The `$v of $m` form is 2.x syntax and will be rejected by TypeDB 3.8.1 at runtime. The spec's section 8 shows the correct pattern:
  ```typeql
  delete
    $m has $old_v, has $old_ts;
  ```
  Every migration after schema-metadata entity type is defined will fail on the update path.

- [ ] **Transaction leak — read transactions never committed or rolled back**
  `crates/migrate/src/typedb_ops.rs:41–51`, `101–118`, `123–127`

  `schema_metadata_exists`, `read_schema_version`, and `is_database_empty` all open a read transaction via `pool.read_transaction()` but never call `.rollback().await`. `TypeDbTransaction` has no `Drop` impl that closes the transaction. This holds server-side resources indefinitely. All three read transaction callers must call `tx.rollback().await` (or equivalent cleanup) after use.

- [ ] **`execute_schema` does not consume `QueryAnswer` stream — schema DDL may not be fully applied**
  `crates/migrate/src/transaction.rs:118–130`

  `execute_schema` calls `self.inner.query(typeql).await` but returns `Ok(())` immediately without consuming the resulting `ConceptRowStream`. TypeDB 3.x server-side processing may only complete upon stream consumption. The function must drain the answer stream (or check the answer variant) before returning success.

- [ ] **`hostname` crate version mismatch — potential compile failure**
  `Cargo.toml:58`

  Workspace declares `hostname = "0.4"` but `tracker.rs:184` pattern-matches on `Ok(h)` / `Err(_)` — the 0.3-style `Result`-returning API. Verify which API `hostname 0.4` exposes or pin to `"0.3"` as the spec specifies. If the `get()` signature changed to return `OsString` directly in 0.4, this is a compile error.

- [ ] **`validate` command does not implement type-name comparison — acceptance criterion unmet**
  `crates/migrate/src/commands/validate.rs`

  The spec (section 11, steps 5–7) requires comparing the set of defined TypeDB types after applying migrations against an expected baseline. The current implementation only applies migrations and prints "All migrations applied successfully" — the type-name comparison step is absent entirely. The `validate` command cannot satisfy the acceptance criterion "exits non-zero when schema drift is detected."

---

### Warnings (should fix)

- [ ] **`update_schema_metadata` query structure — verify stage separators**
  `crates/migrate/src/typedb_ops.rs:80–84`

  After fixing the `of` syntax above, verify the concatenated `match/delete/insert` string uses correct separator formatting for the TypeDB 3.x parser. Each clause must be properly delimited per the spec's section 8 example.

- [ ] **`tracker.rs` DDL uses `BIGINT` for `duration_ms` but spec specifies `INTEGER`**
  `crates/migrate/src/tracker.rs:36`

  The spec PostgreSQL DDL specifies `duration_ms INTEGER`. The implementation creates `duration_ms BIGINT` and maps to `i64`. If another system creates the table using the spec DDL with `INTEGER`, binding an `i64` may be rejected. Either change DDL to `BIGINT` and update the spec, or cast to `i32` with overflow protection.

- [ ] **`discover_migrations` returns misleading `FileNotFound` error for invalid filenames**
  `crates/migrate/src/migration.rs:82–86`

  When a `.tql` file does not match the `NNNN-*.tql` pattern, the error message says "Migration file not found: {path}" — but the file exists; it just has an invalid name. A dedicated `InvalidFilename` variant would give operators a clear diagnostic.

- [ ] **Checksum verification silently skips deleted applied migration files**
  `crates/migrate/src/commands/apply.rs:50–59`

  The spec (section 9, step 6) requires verifying no checksum mismatches on applied migrations. The check uses `migrations.iter().find(...)` — if an applied migration's file has been deleted from `migrations_dir`, the check is silently skipped. A deleted applied migration file should be flagged as an error.

- [ ] **`parse_migration_file` is private — breaks public API contract in spec**
  `crates/migrate/src/migration.rs:130`

  The spec (section 6) declares `pub fn parse_migration_file(path: &Path) -> Result<MigrationFile>`. The implementation makes it private and changes the signature. Tests pass because they are in the same module, but the public API contract is broken for external callers.

- [ ] **Migration file `0007-define-schema-metadata.tql` uses `# Safety: safe` (lowercase)**
  `schemas/typedb/migrations/0007-define-schema-metadata.tql:3`

  The spec mandates `# Safety: SAFE` (uppercase). The code normalises to uppercase before comparing so behavior is correct, but this deviates from the spec's documented format.

---

### Notes (optional improvements)

- The `apply` command's "dynamic schema-metadata detection" pattern (checking existence after each migration rather than hardcoding version 7) is a good implementation of the spec's critical requirement.

- The `fresh` command relies on `TypeDbPool::connect` auto-creating the TypeDB database rather than explicitly creating it. The spec step 3 says "If database does not exist: create it via the TypeDB driver." This works implicitly but could be confusing if `connect` behavior changes.

- `tracker.rs` correctly handles the CI environment for `applied_by` by checking `CI` env var and falling back to `CI_APPLIED_BY`, matching the spec exactly.

- Host/port parsing logic is duplicated between `config.rs` and `validate.rs`. Deduplication would improve maintainability.

---

### What is Correct (post round-2 fixes)

- Error types in `error.rs` use `thiserror` and match the spec.
- All SQL queries use parameterized binds — no string interpolation.
- `migration.rs` correctly detects sequence gaps, sorts by version, skips undo files, and computes SHA-256 checksums.
- Unit tests for checksum, gap detection, and header parsing are present and correct.
- `apply` command correctly halts on failure and does not record a failed migration.
- `MigrateConfig::from_env` makes `DATABASE_URL` required and other fields optional with defaults.
- `schema-metadata` entity type is now defined in `0007-define-schema-metadata.tql` migration.
- DML operations (create/update schema-metadata) now use write transactions, not schema transactions.
- User-id injection removed from schema operations that don't require multi-tenancy.
- `is_undo` bind fixed to `false` for forward migrations.
- `schema_metadata_exists` re-checked inside migration loop (not stale boolean).
- Datetime literals use `datetime("...")` TypeDB 3.x function syntax.
- `validate.rs` exit-via-`process::exit` removed in favor of `Err(...)` propagation.
- `tracker::remove` and `tracker::repair` methods implemented.
