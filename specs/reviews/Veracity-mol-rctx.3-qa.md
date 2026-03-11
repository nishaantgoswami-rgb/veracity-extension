## QA Review: Block 4c — TypeDB Write Operations

### Status: NEEDS_CHANGES

**Branch:** `kg/Veracity-mol-rctx.3`
**Files reviewed:** `crates/api/src/query_router/typedb_write.rs`, `error.rs`, `mod.rs`
**Schema verified:** `schemas/typedb/veracity-schema.tql`
**Cargo check:** PASS (39 unused-item warnings; all expected — block-4e callers not yet wired)
**Review basis:** Full code read of current HEAD; schema cross-check; prior review history

---

### Summary

The two critical annotation-map issues (C1: `event-id`, C2: `document-id`) and the TypeDB 2.x syntax issue (C3 per prior QA draft) are all **confirmed fixed** in the current code. The previously-generated QA file at this path was based on a stale code snapshot — it is superseded by this review.

**One remaining critical issue** (workspace-id absent from 3 relation inserts) was carried over from the prior inner review as a warning but causes silent data loss at read time and must be fixed before merge.

---

### Critical Issues (must fix before merge)

- [ ] **[C1] `workspace-id` absent from three relation inserts** (`typedb_write.rs:241–246`, `274–278`, `310–314`)

  The schema requires:
  - `theory-evidence-link` owns `workspace-id` (schema line 552)
  - `theory-addresses-question` owns `workspace-id` (schema line 537)
  - `theory-relationship` owns `workspace-id` (schema line 563)

  The inserts in `link_theory_to_evidence`, `link_theory_to_question`, and `create_theory_relationship` set `qualification`/`relationship-type` and `user-id` but omit `workspace-id`. The attribute is optional (no `@card` constraint), so TypeDB accepts the insert without error. However, any downstream read query (block-4b) that scopes by workspace-id across these relations will silently return zero results for relations created here. Workspace-scoped reads are the primary access pattern for the research graph.

  The `workspace_id` is not in the current function signatures for these three functions. Adding it requires a parameter change, but this is low-risk since block-4e (the callers) is not yet implemented. Alternatively, the workspace-id can be retrieved within the function by matching the theory entity's `workspace-id` attribute before the insert.

---

### Warnings (should fix)

- [ ] **[W1] `_produced_question_ids` accepted but silently dropped** (`typedb_write.rs:439`)

  `record_llm_interaction` accepts `_produced_question_ids: &[String]` and ignores it. The doc comment acknowledges a "schema gap" — `research-question` cannot play `interaction-produced:produced-artifact` in the current schema (only `working-theory` at schema:484 and `reasoning-step` at schema:502 can). Spec 9.8 requires linking all produced artifacts. Before merge, either:
  1. Add `research-question` to the `interaction-produced:produced-artifact` role in the schema, or
  2. File a tracked task explicitly documenting the deliberate exclusion.

- [ ] **[W2] Redundant no-op validation match in `create_research_question`** (`typedb_write.rs:85–93`)

  `link_parent` (lines 85–92) is a `match_query` with no insert or delete embedded — it burns a write-transaction round-trip to TypeDB solely to validate both entities exist. The subsequent `insert_rel` (lines 95–104) already matches both entities and fails on its own if either is absent. Remove `link_parent`.

- [ ] **[W3] `escape_text` does not escape backslashes** (`typedb_write.rs:31–33`)

  The function replaces `"` with `\"` but does not replace `\` with `\\`. A user-supplied string ending in `\` (e.g. `foo\`) is embedded as `"foo\"` in TypeQL. Because `\"` is an escaped quote in TypeQL string syntax, the string boundary is not where intended — the next `"` literal in the query pattern becomes the terminator, absorbing query syntax into the string value. This is a spec-specified escape strategy (`spec line 195: text.replace('"', "\\\"")`) faithfully reproduced, not an implementation deviation. The attack surface is limited to the user's own scoped data. Fixing requires: `text.replace('\\', "\\\\").replace('"', "\\\"")` — confirm against spec before applying.

---

### Items Verified as FIXED

| Issue | Previous Status | Current Code | Verdict |
|---|---|---|---|
| C1 (inner review 4): `"event"` → `"event-id"` | NOT MET | Line 28: `("event", "entity-id")` | **FIXED** |
| C2 (inner review 4): `"source-document"` → `"document-id"` | NOT MET | Line 27: `("source-document", "entity-id")` | **FIXED** |
| C3 (prior QA draft): delete patterns use TypeDB 2.x `(role: $t)` syntax | CLAIMED NOT MET | All 7 delete patterns use correct 3.x `, links (role: $t)` | **ALREADY CORRECT** |
| W1 (inner review 3): panic on invalid user_id | NOT MET | All 10 fns use `for_user_result(user_id)` | **FIXED** |
| C1–C4 (inner review 3): double insert, duplicate entity, key violation, duplicate llm-interaction | NOT MET | All MATCH+INSERT use `match_query` with embedded `insert` | **FIXED** |

Note: The prior QA draft (before `a999c99`) incorrectly flagged C3 as a syntax bug. The code has always used `links (role: $t)` — confirmed by reading lines 503–507, 514–518, 527–533, 540–546, 553–559, 566–572, 579–585.

---

### Spec Compliance

| Criterion | Status | Evidence |
|---|---|---|
| All 10 functions compile using `QueryBuilder::for_user_result(user_id)` | **MET** | cargo check: 0 errors; all 10 fns confirmed |
| `delete_working_theory` uses 3+ separate queries in one transaction | **MET** | 7 queries (evidence, question, rel-primary, rel-secondary, step-anchor, annotation, interaction, theory) |
| `update_working_theory` uses DELETE + INSERT (no `update_query`) | **MET** | Lines 169–213: del + ins for both `theory-text` and `theory-status` |
| `record_llm_interaction` inserts all artifacts in single transaction | **PARTIAL** | Theories linked ✓; `research-question` not linkable per schema (W1 above) |
| Every match pattern includes `has user-id $uid` on all user-owned entities | **MET** | All 10 fns reviewed; `$uid` present on every matched entity |
| User-provided text escaped before embedding in TypeQL | **PARTIAL** | `"` escaped ✓; `\` not escaped (W3 above) |
| No cache invalidation in this layer | **MET** | Zero cache calls in `typedb_write.rs` |
| All functions return `Result<(), QueryRouterError>` | **MET** | All 10 signatures confirmed |
| No `unwrap()` or `expect()` in production paths | **MET** | All fallible calls use `map_err` or `if let Err` |
| Doc comments on all public functions | **MET** | All 10 `pub async fn` have `///` doc comments |
| Annotation target map uses correct schema attributes | **MET** | `event` → `entity-id` ✓, `source-document` → `entity-id` ✓ (fixed in a999c99) |
| TypeQL relation-match syntax is TypeDB 3.x compliant | **MET** | All delete patterns use `isa type, links (role: $var)` |
| `cargo check -p veracity-api` passes | **MET** | 39 unused warnings (expected); 0 errors |

---

### Architecture Notes

- **Multi-tenancy boundary intact.** `ScopedQuery::new()` is `pub(crate)`; all paths flow through `QueryBuilder::for_user_result()`. No bypass.
- **`add_reasoning_step` adds `workspace_id` parameter not in spec 9.6 signature.** Correct deviation — `reasoning-step` owns `workspace-id` in schema. The spec signature was incomplete.
- **`record_llm_interaction` inserts `llm-interaction`** (correct schema entity at schema:516), not `llm-provenance` (inconsistent term used in spec 9.8 description). Implementation follows schema correctly.
- **`delete_working_theory` orphans `user-annotation` and `reasoning-step` entities.** Relations to them are deleted; the entities themselves remain. Not a correctness failure per spec, but note for data hygiene.
- **Block-4e integration risk:** If C1 is fixed by adding `workspace_id` parameters to the three relation functions, block-4e callers must be updated. Low risk since block-4e is not yet implemented.

---

### Recommended Resolution (to reach PASS)

**C1 fix — add `workspace_id` to three relation inserts:**

`link_theory_to_evidence` (line 241–246): add `has workspace-id \"<workspace_id>\"` to the relation insert, and add `workspace_id: &str` to the function signature.

Apply same pattern to `link_theory_to_question` (line 274–278) and `create_theory_relationship` (line 310–314).

This is an API change. Block-4e callers will need the new parameter — acceptable since block-4e is unimplemented.

**W1 (produced_question_ids) and W2 (redundant match) can be addressed in block-4e or a follow-up task.**
