## Review: Block 4c — TypeDB Write Operations

### Status: NEEDS_CHANGES

**Branch:** `kg/Veracity-mol-rctx.3`
**Primary file reviewed:** `crates/api/src/query_router/typedb_write.rs`
**Review iteration:** 4 (C1–C4, W1 from iteration 3 all resolved; new issues below)

---

### Resolved from Previous Review (iteration 3)

All four critical issues (C1–C4) and warning W1 from iteration 3 are confirmed resolved:

- **C1** (double `insert` via `insert_query`) — RESOLVED. All MATCH+INSERT operations now correctly use `match_query` with the `insert` keyword embedded in the pattern string.
- **C2** (`update_working_theory` duplicate entity via `insert_query`) — RESOLVED. The insert step now passes the entity match in the MATCH clause via `match_query`.
- **C3** (`create_research_question` key constraint violations) — RESOLVED. Parent-link queries use `match_query`.
- **C4** (`record_llm_interaction` duplicate `llm-interaction` per loop iteration) — RESOLVED. Loop uses `match_query` producing valid MATCH+INSERT.
- **W1** (panic on invalid user_id) — RESOLVED. All 10 functions use `QueryBuilder::for_user_result(user_id)`.

---

### Critical Issues (must fix)

- [ ] **[C1] `event-id` attribute does not exist in schema** (`typedb_write.rs:28`)

  `TARGET_TYPE_TO_KEY_ATTR` maps `"event"` to `"event-id"`. The `event` entity is defined as `entity event sub evidence-entity, owns occurred-at;` (schema line 177). It inherits `entity-id @key` from `evidence-entity` — there is no `event-id` attribute anywhere in `veracity-schema.tql`. Any call to `create_annotation` with `target_type = "event"` generates:
  ```
  $t isa event, has event-id "<target_id>", has user-id $uid;
  ```
  TypeDB will reject this at query validation time. Fix: change the `"event"` entry to `"entity-id"`.

- [ ] **[C2] `source-document` mapped to `document-id` instead of its `@key` attribute** (`typedb_write.rs:27`)

  `TARGET_TYPE_TO_KEY_ATTR` maps `"source-document"` to `"document-id"`. The schema comment at line 196 explicitly states: `"document-id is kept as a non-key secondary identifier for backwards compatibility with the PostgreSQL CDC path."` The actual key is `entity-id @key` (inherited). `document-id` is not present on every `source-document` node — documents inserted via the TypeDB write path (not CDC) may lack it entirely. Annotation queries will silently fail to find the target. Fix: change the `"source-document"` entry to `"entity-id"`.

---

### Warnings (should fix)

- [ ] **[W1] `workspace-id` missing on three relation inserts** (`typedb_write.rs:244`, `277`, `313`)

  `theory-evidence-link` (schema line 552), `theory-addresses-question` (schema line 537), and `theory-relationship` (schema line 563) all own `workspace-id`. The inserts for all three relations set only `user-id` and the relation-specific attributes. Any future query that filters these relations by `workspace-id` will silently return no results for relations created here. The `workspace_id` is available at the call site (the theory entity carries it); add `workspace_id: &str` parameters and include `has workspace-id \"{}\"` in each relation insert.

- [ ] **[W2] `produced_question_ids` silently dropped with no tracked follow-up** (`typedb_write.rs:439`)

  `_produced_question_ids` is accepted but ignored. The doc comment acknowledges the schema gap (`research-question` cannot play `interaction-produced:produced-artifact`). The spec section 9.8 requires linking all produced artifacts in a single transaction. Either add `research-question` to the `interaction-produced:produced-artifact` role in the schema or file a task explicitly documenting the deliberate exclusion.

- [ ] **[W3] Redundant no-op match query in `create_research_question`** (`typedb_write.rs:85–93`)

  The `link_parent` query (lines 85–92) is a pure match with no inserts or deletes — it validates both entities exist but writes nothing. The subsequent `insert_rel` query (lines 95–104) will fail with a TypeDB error if either entity is absent, making this pre-validation redundant. Each query is a full database round-trip inside a write transaction. Remove the `link_parent` query.

---

### Notes (optional improvements)

- `delete_working_theory` uses 7 separate delete queries (spec required minimum 3), also cleaning up `theory-relationship` (both role directions), `step-anchored-by`, `annotation-on`, and `interaction-produced`. This is correct and thorough. ✓
- `validate_target_type()` allowlist pattern is good injection-prevention practice. The C1/C2 issues are data errors in the lookup table, not a flaw in the pattern. ✓
- `escape_text()` applied consistently to all user-provided text fields. ✓
- `tx.rollback()` called before every early-return error path. ✓
- `step-order` (correct schema attribute name) used even though the function parameter is named `chain_position`. ✓
- Tests cover only `escape_text`. TypeQL snapshot tests asserting the generated string for each function would mechanically detect schema attribute name mismatches like C1/C2 without a live TypeDB instance.

---

### Acceptance Criteria Summary

| Criterion | Status |
|---|---|
| All 10 functions compile and use `QueryBuilder::for_user_result(user_id)` | PASS |
| `delete_working_theory` uses 3+ separate queries in one transaction | PASS (uses 7) |
| `update_working_theory` uses DELETE + INSERT | PASS |
| `record_llm_interaction` inserts all artifacts in single transaction | PASS |
| Every match pattern includes `has user-id $uid` | PASS |
| User-provided text escaped before embedding | PASS |
| No cache invalidation in this layer | PASS |
| All functions return `Result<(), QueryRouterError>` | PASS |
| No `unwrap()` or `expect()` in production paths | PASS |
| Doc comments on all public functions | PASS |
| Annotation target map uses correct schema attributes | **FAIL** (C1, C2) |
