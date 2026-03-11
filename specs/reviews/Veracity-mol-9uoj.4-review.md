## Review: Block 2d — Command Implementations (veracity-migrate)
### Status: NEEDS_CHANGES

### Critical Issues (must fix)

- [ ] **Hardcoded TypeDB credentials in all four command files** (`crates/migrate/src/commands/apply.rs:12-13`, `status.rs:9-10`, `validate.rs:10-11`, `fresh.rs:8-9`)

  `TYPEDB_USERNAME = "admin"` and `TYPEDB_PASSWORD = "password"` are hardcoded as module-level constants and used to construct `TypeDbConfig` in every command. The `veracity-typedb` crate already loads these from `TYPEDB_USERNAME` / `TYPEDB_PASSWORD` environment variables in `TypeDbConfig::from_env()`. By bypassing that path, it is impossible to configure non-default credentials without recompiling. Fix: add `typedb_username` and `typedb_password` fields to `MigrateConfig` (populated from env vars with defaults matching the current hardcoded values), and use `config.typedb_username` / `config.typedb_password` when constructing `TypeDbConfig` in each command.

- [ ] **TypeDB connection pool constructed inside per-migration loop** (`crates/migrate/src/commands/apply.rs:108-136`)

  `TypeDbPool::connect()` is called on every iteration of `for migration in &pending`. This creates a new TCP connection pool per migration, which is both slow and an anti-pattern — connection pools exist precisely to be reused across operations. On a database with many pending migrations this will cause unnecessary connection churn and could trigger TypeDB's connection limits. Fix: move the `TypeDbPool::connect()` call above the loop so a single pool is created once and passed to all migration operations.

### Warnings (should fix)

- [ ] **`validate.rs` function signature deviates from spec** (`crates/migrate/src/commands/validate.rs:14`)

  The spec defines `pub async fn run(config: &MigrateConfig, typedb_host_override: Option<&str>) -> crate::error::Result<()>`. The implementation uses `Option<String>` instead of `Option<&str>`. The call site in `main.rs:97` passes `typedb_host` as `Option<String>` (from clap), so it compiles, but the signature differs from the spec's contract. This matters for testability — tests would need to own a `String` rather than borrow a `&str`.

- [ ] **`apply.rs` does not print the `Reason:` field before the interactive confirmation prompt** (`crates/migrate/src/commands/apply.rs:68-93`)

  The spec requires (Interactive Confirmation step 2): "Print the `Reason:` from the header." The implementation prints `WARNING: Migration {version} ({description}) is UNSAFE` but never prints the reason. The root cause: `MigrationFile` in `migration.rs` does not have a `reason` field — `parse_header()` parses `# Reason:` lines but discards them. An operator asked to confirm an unsafe migration will see no explanation of why it is unsafe. Fix: add `reason: Option<String>` to `MigrationFile`, parse `# Reason:` in `parse_header()`, and print it in `apply.rs` between the WARNING line and the `[y/N]` prompt.

- [ ] **`validate.rs` TypeQL query missing `select` clause** (`crates/migrate/src/commands/validate.rs:149`)

  The spec states the query: `match $t type $type_label; select $type_label;`. The implementation uses only `match $t type $type_label;`. In TypeDB 3.x, a bare `match` in a data transaction returns all bound variables including `$t` (the type concept node) and `$type_label`. The code at line 166 calls `row.get("type_label")` and then `concept.try_get_string()` — but `$type_label` in this query is bound to a type label value, while `$t` is the type concept. Without `select $type_label;`, the driver may return the concept under the name `$t` rather than `type_label`, causing `row.get("type_label")` to return `None` on every row and producing an empty set of defined types. This would make validate always report all canonical types as "missing" and exit 1. Fix: add `select $type_label;` to the query as the spec requires.

- [ ] **`std::process::exit()` called from inside async command handlers, bypassing async Drop** (`apply.rs:172`, `validate.rs:63`, `validate.rs:75`, `validate.rs:100`, `validate.rs:109`)

  Calling `std::process::exit()` inside an async function skips all async cleanup: connection pool shutdown, in-flight transaction rollbacks, and tracing flush. The spec says all errors propagate via `Result<T, MigrateError>` to `main()`. The validate command's special exit codes (0/1/2) can be encoded as `MigrateError` variants and interpreted in `main()`. The apply command's error-halt at line 172 should `return Err(...)` rather than calling `exit`. The only acceptable `std::process::exit()` locations are in `main()`.

- [ ] **`schema-metadata` entity type is absent from `veracity-schema.tql`** (cross-cutting: `typedb_ops.rs`, `commands/apply.rs`, `commands/status.rs`, `commands/validate.rs`)

  `typedb_ops.rs` operates on entity type `schema-metadata` with attributes `schema-version` (integer) and `schema-applied-at` (datetime). None of these three type names appear in `schemas/typedb/veracity-schema.tql`. The spec says the entity type is defined by one of the migrations. However, `validate.rs` compares the set of types defined in the temp database after all migrations are applied against `veracity-schema.tql` — types present in TypeDB but absent from the canonical schema file are reported as "Extra types". After a successful migration run that defines `schema-metadata`, validate will always report it (and its attributes) as extra and exit 1. The validate command's v1 scope must either: (a) add `schema-metadata`, `schema-version`, and `schema-applied-at` to `veracity-schema.tql`, or (b) maintain an explicit allowlist of tool-internal types to exclude from the comparison.

### Notes (optional improvements)

- **"Already up to date" printed incorrectly when UNSAFE migration is aborted** (`apply.rs:177-185`): When the user declines an UNSAFE migration prompt, `run()` returns `Ok(())` with `applied_count == 0` but `pending.is_empty() == false`. The condition `applied_count > 0 || !pending.is_empty()` evaluates to true (second branch), entering the summary block. Then `applied_count` is 0 so it falls to the `else` and prints "Already up to date" — misleading since there are still pending migrations that were intentionally skipped. The condition should be restructured.

- **TypeDB connection config duplicated across all four command files**: All four commands manually split `config.typedb_host` on `:` and construct `TypeDbConfig` with identical pool sizes and timeouts. A private helper `fn make_typedb_config(config: &MigrateConfig) -> TypeDbConfig` would eliminate this repetition.

- **`status.rs` does not call `tracker.ensure_table()`** (`status.rs:19-20`): On a first-run environment where no migrations have been applied yet, `tracker.applied()` will fail with a PostgreSQL "relation does not exist" error. If `status` is intended to work on a fresh database, `ensure_table()` should be called here (it is idempotent).

- **`validate.rs:100` calls `std::process::exit(0)` on success**: The success path can simply `return Ok(())` and let `main()`'s normal completion exit with code 0. Calling `exit(0)` here is redundant.
