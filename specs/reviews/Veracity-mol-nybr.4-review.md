## Review: Block 3d — Per-Table Transformers

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **[C1] `articles.rs`/`workspaces.rs`: `user_id` None → empty string injected as `has user-id ""`**
  File: `crates/cdc-worker/src/transformer/articles.rs:36` and `workspaces.rs:31`
  When `row.user_id` is `None`, `unwrap_or_default()` produces `""`, and `escape_typeql_string("")` generates `has user-id ""` in the TypeQL. This inserts a semantically invalid empty-string user-id attribute into TypeDB with no error raised. Desktop-mode rows should either be rejected with `CdcError::MissingUserId` or explicitly documented with a sentinel value the query layer expects.

- [ ] **[C2] `TypeqlOp::with_dependency()` silently overwrites — multi-dependency ops lose all but the last**
  File: `crates/cdc-worker/src/transformer/mod.rs:127,173` and `claims.rs:93–95`, `entity_links.rs:138–139`
  `with_dependency()` sets `self.depends_on = Some(depends_on)`, overwriting any prior value. Chaining two calls (as done for `claim_source_op` and `claim_about_op`) silently drops the first dependency. The topo-sort does not see the claim dependency, so claim-source relations could be scheduled before their claim entity is inserted.
  Fix: Change `depends_on: Option<TypedbRef>` to `Vec<TypedbRef>` and update the topo-sort, or pick only the tightest dependency and document the constraint explicitly.

- [ ] **[C3] `claims.rs`: `claim-about` op missing the idempotency `not { ... }` guard required by spec**
  File: `crates/cdc-worker/src/transformer/claims.rs:100–108`
  The spec defines a `not { (asserting-claim: $c, about-entity: $e) isa claim-about; };` guard in the match clause. The implementation omits it entirely. Without this, re-running the op creates duplicate `claim-about` relations (no `@key` on relations in this schema to prevent duplicates). Spec requirement: "All inserts use idempotent `not { ... }` guard pattern matching on the `@key` attribute."

- [ ] **[C4] `claims.rs`: `ClaimRow` struct missing `claim_date` field selected by the SQL query**
  File: `crates/cdc-worker/src/transformer/claims.rs:7–36`
  The SQL SELECT includes `c.claim_date` but `ClaimRow` has no `claim_date` field. `sqlx::FromRow` maps by column name; the presence of `claim_date` in the result set with no matching struct field will cause a runtime panic on deserialization. Either add `claim_date: Option<chrono::DateTime<chrono::Utc>>` to `ClaimRow` (and use it as `extracted-at` per spec), or remove it from the SELECT.

---

### Warnings (should fix)

- [ ] **[W1] All transformers: `match` keyword missing from generated TypeQL queries**
  Files: `articles.rs:38–84`, `claims.rs:54,66`, `entities.rs:105`, `entity_links.rs`, `workspaces.rs:44`
  The generated TypeQL starts with `not { ... };\ninsert\n  ...` — a bare `not { ... }` without a preceding `match` is invalid TypeQL 3.x syntax. TypeDB will reject these queries. Tests only check `contains("not {")` and do not verify the query starts with `match`, so tests pass while the emitted TypeQL is broken.
  Fix: Prefix all assembled queries with `match\n  `.

- [ ] **[W2] `entity_links.rs`: Nullable `source_location` defaults to `""` instead of being omitted**
  File: `crates/cdc-worker/src/transformer/entity_links.rs:117–120`
  `unwrap_or_default()` on `Option<String>` produces `""`, and the provenance insert unconditionally emits `has source-location ""`. Optional attributes should be omitted when NULL (follow the `if let Some(...) { ... }` pattern used in `articles.rs`).

- [ ] **[W3] `workspaces.rs`: No tests — spec requires unit test for workspace anchor node**
  File: `crates/cdc-worker/src/transformer/workspaces.rs`
  Every other transformer file has a `#[cfg(test)]` module. `workspaces.rs` has none. Spec acceptance criteria explicitly require: "Unit test: transformer produces correct TypeQL for a workspace anchor node."

- [ ] **[W4] `claims.rs`: Double semicolon `;;` in emitted TypeQL for claim-source and claim-about ops**
  File: `crates/cdc-worker/src/transformer/claims.rs:81,86–87`
  `claim_source_insert` already ends with `;` (from the inner format string), and the outer `format!("{}\ninsert\n  {};", ...)` appends another `;`, producing `...;;` — a syntax error. Same issue in the claim entity insert and `claim_about` op.

---

### Notes (optional improvements)

- `mod.rs` has a blanket `#[allow(dead_code)]` at the module level (line 1), which is broader than needed and hides real dead code warnings. Scope it only to the specific field (`pg_pool`) that is intentionally unused.

- `ClaimRow.confidence_score` is selected from the DB but never used in TypeQL output (consistent with the schema — `claim` does not own `confidence_score`). Add a `#[allow(dead_code)]` or `#[allow(unused)]` annotation with a comment explaining it is reserved for future scoring features, or remove it from the SELECT.

- `articles.rs` test `test_article_typeql_structure()` reimplements the formatting logic in the test body instead of calling `transform_article`. This means bugs in the actual production function are not caught. Extract the TypeQL formatting into a pure (non-async) helper function and test that directly.
