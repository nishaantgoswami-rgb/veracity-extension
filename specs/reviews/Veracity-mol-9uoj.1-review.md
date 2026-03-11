## Review: Block 2a — Crate Scaffolding, Config, Error Types, Migration Parser

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **Inverted warn condition in `parse_header` causes spurious warnings on every SAFE migration**
  `crates/migrate/src/migration.rs:203–205`

  The guard `if safety == Safety::Safe { tracing::warn!(...) }` fires for every migration whose `Safety:` header reads "SAFE", not just for migrations where the header is absent. The function initialises `safety = Safety::Safe` as a default and only flips it to `Unsafe` if the header says "UNSAFE". After the loop, the only way to distinguish "found SAFE" from "found nothing" is with a separate boolean. The current code emits the warning for literally every correctly-annotated safe migration.

  Fix: introduce `let mut found_safety = false;` before the loop, set it to `true` inside the Safety arm, and change the post-loop guard to `if !found_safety { tracing::warn!(...); }`.

- [ ] **Duplicate (identical) `starts_with` arms in `parse_header` safety check**
  `crates/migrate/src/migration.rs:176`

  ```rust
  if trimmed.starts_with("# Safety:") || trimmed.starts_with("# Safety:")
  ```
  Both sides of the `||` are identical — dead code that obscures intent. Remove the duplicate.

- [ ] **`discover_migrations` silently swallows parse errors**
  `crates/migrate/src/migration.rs:67`

  ```rust
  if let Ok(migration) = parse_migration_file(&path) {
  ```
  Any `.tql` file that fails to parse (I/O error, malformed filename, permission denied) is silently dropped. The spec requires "error on sequence gaps or unparseable filenames". Change to `parse_migration_file(&path)?` and propagate errors.

---

### Warnings (should fix)

- [ ] **Missing test for `parse_migration_file` with absent Safety header**
  `crates/migrate/src/migration.rs:288–294`

  The spec (line 337) requires: "parse_migration_file() — defaults to Safety::Safe with warning when header missing". The existing test covers the private `parse_header` function but not the public API path. Add a test calling `parse_migration_file` on a temp file with no `# Safety:` line.

- [ ] **Fixed temp directory names in tests risk stale-state failures**
  `crates/migrate/src/migration.rs:298–382`

  `migrate_test_discover` and `migrate_test_gap` are fixed names in `$TMPDIR`. Add `tempfile = "3"` to `[dev-dependencies]` in `crates/migrate/Cargo.toml` and use `tempfile::tempdir()` for guaranteed cleanup and uniqueness.

- [ ] **`MissingDataMigration` error variant defined but never raised**
  `crates/migrate/src/error.rs:14–15`

  The spec requires UNSAFE migrations to declare a `Data-migration:` path. The parse code reads the field but never validates its presence for UNSAFE migrations. If validation belongs in a later block, add a comment: `// Validated in commands::apply`.

---

### Notes (optional improvements)

- **Redundant double `-undo-` check**: Outer `continue` at line 59–63 makes the inner check at lines 68–72 dead code. Remove the inner check.
- **Two separate `impl MigrateConfig` blocks** in `config.rs`: merge into one per project convention.
- **Workspace dependency alignment**: `crates/migrate/Cargo.toml` re-declares workspace deps with inline versions instead of `{ workspace = true }`. Switch to `workspace = true` for consistency.
- **`test_checksum` tests**: First test only checks string length; redundant given `test_checksum_known_input`. Consider removing it.
- **`trim_start_matches("# Safety:")` strips characters, not the substring**: Use `.strip_prefix("# Safety:").unwrap_or("").trim()` instead.
- **Config error logged via `eprintln!`** (`main.rs:83`): `tracing_subscriber` is already initialised at that point; use `tracing::error!` for consistency.
- **`hostname` crate declared but unused**: Will produce a `cargo check` warning. Gate behind a feature or defer until `applied_by` is implemented in Block 2b.
- **`MigrateConfig::with_cli_overrides` calls `from_env()` unconditionally**: If `DATABASE_URL` is absent, `from_env()` errors before CLI overrides are applied. This breaks subcommands that only need TypeDB. Fix: make `pg_url` optional in `from_env()` and error only when the final merged config is missing it for commands that require PostgreSQL.
