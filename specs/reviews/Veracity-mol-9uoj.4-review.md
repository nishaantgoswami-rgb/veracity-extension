## Review: Block 2d — Command Implementations (veracity-migrate: apply, status, validate, fresh)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **`validate.rs` — `try_get_string()` always returns `None` for Type concepts; `get_defined_types()` always returns empty set**

  The query `match $t type $type_label; select $type_label;` binds `$type_label` to an `EntityType`, `RelationType`, `AttributeType`, or `RoleType` concept. The TypeDB 3.8.1 API documents `try_get_string() -> Option<&str>` as returning `Some` only when the concept is a `Value(Value::String(...))`. Type concepts return `None` from this method. The correct extractor is `concept.get_label()` or `concept.try_get_label()`. As written, `defined_types` will always be an empty `HashSet`, and every run of `veracity-migrate validate` will fail with a `ValidationMismatch` listing every canonical schema type as "missing". This makes the validate command completely non-functional.

  **Fix**: replace `concept.try_get_string()` with `concept.try_get_label()` in `validate.rs`.

- [ ] **`apply.rs` — Declining an unsafe migration `continue`s to next migration; spec requires aborting the entire run**

  When the user enters anything other than `y`/`Y`, the code sets `skipped_unsafe = true` and calls `continue`, moving on to the next migration. Per the spec (Interactive Confirmation section): "Anything else aborts." Rejecting an unsafe migration must halt the entire apply run — continuing to apply later migrations over a skipped unsafe migration corrupts the migration sequence.

  **Fix**: return an error or early `Ok(())` after the `"Aborted."` print instead of `continue`.

- [ ] **`validate.rs` — `typedb_host_override` is captured as `_host` and never used; temp database always uses `config.typedb_host`**

  The spec says "Use --typedb-host flag if provided (allows pointing to a throwaway instance)." The parameter is shadowed by `_host` (underscored, unused) and the pool is constructed from `config.typedb_host`. In CI, the flag has no effect — validation always runs against the production TypeDB host.

  **Fix**: construct a modified config with `typedb_host` replaced by the override value before calling `make_typedb_config`.

- [ ] **`fresh.rs` — `is_database_empty()` called before checking if database exists; bootstrapping a new environment fails with opaque error**

  The spec algorithm is: check if database exists → if absent, create it → then check emptiness. The code skips the existence check and directly calls `is_database_empty()`. If the target database does not exist, the pool/connection fails with an opaque error rather than creating the database. This breaks `fresh`'s primary use case.

  **Fix**: use the TypeDB driver directly to call `databases().contains()` before constructing the pool, then create the database if absent, then construct the pool.

- [ ] **`apply.rs` — Early return on empty pending list bypasses checksum verification; tampered applied migrations are silently ignored on up-to-date runs**

  The spec requires verifying checksums of already-applied migrations as part of the normal apply path. The code returns `Ok(())` ("Already up to date") before the checksum verification loop executes. A tampered migration file will only be caught when new migrations are pending.

  **Fix**: move the checksum verification block before the `if pending.is_empty()` early return.

---

### Warnings (should fix)

- [ ] **`apply.rs` — `stdin().read_line()` failure silently returns `Ok(())`**

  When `read_line` errors (e.g., stdin closed in a CI pipe), the code returns `Ok(())` — silent success with no migrations applied and no error message. This exits 0 with no work done, which is dangerous in automated pipelines.

  **Fix**: return an error on `read_line` failure.

- [ ] **`validate.rs` — Redundant sequence-gap check duplicates `discover_migrations()` internal check**

  `discover_migrations()` already checks for sequence gaps and returns `Err(MigrateError::SequenceGap)`. The manual loop in `validate.rs` re-implements the same check with a hardcoded assumption that migrations start at version 1 — would spuriously error if migrations start at 0.

  **Fix**: remove the manual loop and rely on `discover_migrations`'s built-in check.

- [ ] **`status.rs` — Tracker URL not printed; spec format requires `Tracker: PostgreSQL @ {pg_url}`**

  Output shows `Tracker: PostgreSQL` without the URL. The spec output format explicitly includes `@ {pg_url}`, which is important in multi-environment deployments.

- [ ] **`apply.rs` — CI confirmation bypass emits `tracing::warn!` for an expected, normal code path**

  When `--confirm` is set and an unsafe migration is encountered, the code emits `warn!("Skipping confirmation for unsafe migration in CI mode")`. This is the intended, correct behavior — not a warning condition. Spurious warnings in CI logs can trigger alert policies.

  **Fix**: change to `tracing::info!`.

---

### Notes (optional improvements)

- **`apply.rs`**: After fixing the abort-on-decline behavior, the `skipped_unsafe` flag becomes unnecessary since the function would have already returned early. Can be removed.

- **`validate.rs`**: The `INTERNAL_TYPES` filter for `schema-metadata`, `schema-version`, `schema-applied-at` is a reasonable defensive measure but would benefit from a comment explaining why these types are excluded from canonical schema comparison.

- **`fresh.rs`**: The spec allows skipping tracker update (recording a synthetic version-0 entry). Current implementation skips it, which is acceptable. The "Run `apply` to sync migration tracker" confirmation message is correct.

- **`main.rs`**: `tracker` is `pub mod tracker` while all other modules are private. If no external consumers exist in the workspace, consider `pub(crate)` or `mod tracker`.

- **`typedb_ops.rs`**: All public functions carry `#[allow(dead_code)]`. These should be removed once command handlers are confirmed stable — dead-code warnings are a useful signal.
