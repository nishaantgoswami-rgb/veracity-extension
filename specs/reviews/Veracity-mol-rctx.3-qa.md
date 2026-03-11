## QA Review: Block 4c — TypeDB Write Operations

### Status: NEEDS_CHANGES

**Branch:** `kg/Veracity-mol-rctx.3`
**Reviewer:** QA gate (final pass before merge)
**Date:** 2026-03-12
**Review basis:** Spec, schema, reference docs, `QueryBuilder` implementation, `cargo check`, TypeDB 3.x syntax guide

---

### Root-Cause Analysis (Why Bead Stalled)

The bead stalled after 5 inner review cycles because **two critical issues from the last review (C1, C2) were never fixed** — the `TARGET_TYPE_TO_KEY_ATTR` lookup table still maps `"event"` to `"event-id"` and `"source-document"` to `"document-id"`, both of which are wrong per the schema. These are two-line fixes. The fast reviewer correctly identified them every cycle but they were never applied to the file.

A third critical issue (C3) is identified in this QA pass: all relation-match patterns in `delete_working_theory` use TypeDB 2.x syntax. This was a spec-level defect that the implementation faithfully copied.

---

### Critical Issues (must fix before merge)

- [ ] **[C1] `event-id` attribute does not exist in schema** (`typedb_write.rs:28`)

  `TARGET_TYPE_TO_KEY_ATTR` maps `"event"` → `"event-id"`. The `event` entity (`schema:177`) is defined as `entity event sub evidence-entity, owns occurred-at;`. It inherits `entity-id @key` from `evidence-entity` — there is no `event-id` attribute anywhere in `veracity-schema.tql`. Any call to `create_annotation` with `target_type = "event"` generates:
  ```
  $t isa event, has event-id "<target_id>", has user-id $uid;
  ```
  TypeDB will reject this at query validation time (attribute `event-id` undefined on `event`).

  **Fix:** Change `("event", "event-id")` → `("event", "entity-id")` at line 28.

- [ ] **[C2] `source-document` mapped to `document-id` instead of its `@key` attribute** (`typedb_write.rs:27`)

  `TARGET_TYPE_TO_KEY_ATTR` maps `"source-document"` → `"document-id"`. The schema comment at lines 196–197 is explicit: `"document-id is kept as a non-key secondary identifier for backwards compatibility with the PostgreSQL CDC path."` The actual key is `entity-id @key` (inherited from `evidence-entity`). Documents inserted via the TypeDB write path do not have `document-id` set — only CDC-ingested documents do. Annotation queries against TypeDB-written source-documents will silently find no target entity and fail.

  **Fix:** Change `("source-document", "document-id")` → `("source-document", "entity-id")` at line 27.

- [ ] **[C3] All 7 relation-match patterns in `delete_working_theory` use TypeDB 2.x syntax** (`typedb_write.rs:504`, `517`, `530`, `543`, `556`, `569`, `582`)

  TypeDB 3.x requires the `links` keyword when matching a relation by role-player from a bound variable. The correct 3.x syntax is:
  ```typeql
  $link isa theory-evidence-link, links (theory: $t);
  ```
  The code uses the TypeDB 2.x form:
  ```typeql
  $link isa theory-evidence-link (theory: $t);
  ```
  Per `docs/reference/typedb-3x-syntax-guide.md` (lines 44–50) and `.opencode/agents/agent/kg-implement.md` (line 32), TypeDB 3.x requires `$rel isa type, links (role: $entity)` — the parenthetical role list directly after the type name is 2.x syntax. All 7 relation-match patterns in the delete queries use this wrong form:
  - `$link isa theory-evidence-link (theory: $t);` (line 504)
  - `$q isa theory-addresses-question (addressing-theory: $t);` (line 517)
  - `$rel isa theory-relationship (primary-theory: $t);` (line 530)
  - `$rel isa theory-relationship (secondary-theory: $t);` (line 543)
  - `$rel isa step-anchored-by (anchor: $t);` (line 556)
  - `$rel isa annotation-on (target: $t);` (line 569)
  - `$rel isa interaction-produced (produced-artifact: $t);` (line 582)

  All 7 will be rejected at runtime by TypeDB 3.8.1.

  Note: This defect originates in the spec itself (spec lines 79, 87 use the 2.x form). The implementor faithfully followed the spec. The spec must be corrected along with the implementation.

  **Fix:** Add `, links` before each role-player group:
  ```
  // Before: $link isa theory-evidence-link (theory: $t);
  // After:  $link isa theory-evidence-link, links (theory: $t);
  ```
  Apply the same pattern to all 7 occurrences.

  **Additional: Insert patterns also need verification** (`typedb_write.rs:98`, `244`, `277`, `313`, `360`, `413`, `462`)

  All relation inserts use the pattern `insert (roles) isa type, has ...`. Per the TypeDB 3.x syntax guide (lines 28–35), the correct 3.x form is `insert type (roles), has ...` (no `isa` after roles). However, this guide was written for a TypeScript codebase (Yantra) and TypeDB 3.x may accept both forms in the Rust driver context. This should be verified against a live TypeDB 3.8.1 instance. If it also requires the new form, all insert patterns would need the same fix.

---

### Warnings (should fix)

- [ ] **[W1] `workspace-id` missing on three relation inserts** (`typedb_write.rs:244`, `277`, `313`)

  Schema definitions:
  - `theory-evidence-link` (schema:552): `owns workspace-id`
  - `theory-addresses-question` (schema:537): `owns workspace-id`
  - `theory-relationship` (schema:563): `owns workspace-id`

  All three relation inserts set `user-id` but omit `workspace-id`. Future queries that filter these relations by `workspace-id` will silently miss them. The `workspace_id` is available at the call site (held by the theory entity). The function signatures for 9.3, 9.4, 9.5 do not currently accept `workspace_id`; adding it would be an API change.

- [ ] **[W2] `_produced_question_ids` silently dropped with no tracked follow-up** (`typedb_write.rs:439`)

  The schema does not allow `research-question` to play `interaction-produced:produced-artifact` — only `working-theory` and `reasoning-step` do (schema:484, 502). The doc comment acknowledges this as a "schema gap." Spec 9.8 requires linking all produced artifacts. Either:
  1. Add `research-question` to the `interaction-produced:produced-artifact` role in the schema, or
  2. Create a tracked issue explicitly documenting the deliberate exclusion so it is not silently forgotten.

- [ ] **[W3] Redundant no-op match query in `create_research_question`** (`typedb_write.rs:85–93`)

  The `link_parent` query (lines 85–92) is a `match_query` with no insert or delete embedded — it validates both entities exist but writes nothing. The subsequent `insert_rel` query (lines 95–104) already matches both entities and fails if either is absent, making this pre-validation an extra round-trip inside a write transaction.

---

### Spec Compliance

| Criterion | Status | Evidence |
|---|---|---|
| All 10 functions compile and use `QueryBuilder::for_user_result(user_id)` | **MET** | `cargo check` passes; all 10 fns use `for_user_result` |
| `delete_working_theory` uses 3+ separate queries in one transaction | **MET** | Uses 7 queries (evidence, question, rel-primary, rel-secondary, step-anchor, annotation, theory) |
| `update_working_theory` uses DELETE + INSERT (no `update_query`) | **MET** | Lines 169–213: del_text → ins_text, del_status → ins_status |
| `record_llm_interaction` inserts all artifacts in single transaction | **MET** | Lines 441–475: one tx, loop over `produced_theory_ids` |
| Every match pattern includes `has user-id $uid` on user-owned entities | **MET** | All 10 fns confirmed; `QueryBuilder` injects `$uid == "..."` |
| User-provided text escaped before embedding in TypeQL | **MET** | `escape_text()` applied to all user text fields |
| No cache invalidation in this layer | **MET** | No Redis/cache calls anywhere in `typedb_write.rs` |
| All functions return `Result<(), QueryRouterError>` | **MET** | All 10 function signatures confirmed |
| No `unwrap()` or `expect()` in production paths | **MET** | Only in `LazyLock::new` inside `query.rs`, which is correct |
| Doc comments on all public functions | **MET** | All 10 `pub async fn` have `///` doc comments |
| Annotation target map uses correct schema attributes | **NOT MET** | C1: `event-id` invalid; C2: `document-id` unreliable |
| TypeQL relation match syntax is TypeDB 3.x compliant | **NOT MET** | C3: 7 delete patterns use 2.x `(role: $t)` instead of 3.x `, links (role: $t)` |
| `cargo check -p veracity-api` passes | **MET** | 39 unused-code warnings, 0 errors (expected — block-4e not wired up) |

---

### Items That PASS (no action needed)

- `ScopedQuery::new()` is `pub(crate)` — multi-tenancy security boundary intact
- All write operations go through `QueryBuilder::for_user_result()` — no bypass paths
- Role names in all TypeQL match schema definitions (checked all 8 relations)
- `theory-relationship` delete covers both `primary-theory` and `secondary-theory` directions
- `delete_working_theory` correctly cleans up: evidence links, question links, theory-relationships (both directions), step-anchored-by, annotation-on, interaction-produced, then theory entity
- `add_reasoning_step` correctly uses `step-order` (schema attribute name) despite parameter being named `chain_position`
- `insert_query` vs `match_query` distinction correct for all 10 functions (C1–C4 from prior review resolved)
- Error mapping via `QueryRouterError::TypeDB(e.to_string())` consistently applied
- No hardcoded credentials or connection strings

---

### Architecture Notes

- This layer is correctly scoped to pure TypeDB write operations. HTTP routing, cache invalidation, and request validation belong in block-4e (not present here — correct).
- The `workspace_id` parameter added to `add_reasoning_step` (not in spec 9.6 signature) is architecturally correct — `reasoning-step` owns `workspace-id` in the schema. A minor spec deviation that improves correctness.
- The `record_llm_interaction` function inserts `llm-interaction` (correct schema entity at schema:516), not `llm-provenance` (which the spec's section 9.8 mentions inconsistently). Implementation follows the schema correctly.
- Orphaned `user-annotation` entities: `delete_working_theory` deletes `annotation-on` relations but not the `user-annotation` entities themselves. This is acceptable per the spec (which only specifies deleting the theory), but may cause data accumulation over time. Not a blocker.
- Block-4e integration: the function signatures are stable. The only potential breaking change is if W1 requires adding `workspace_id` parameters to `link_theory_to_evidence`, `link_theory_to_question`, and `create_theory_relationship` — block-4e callers would need updating.

---

### Recommended Resolution

**Three fixes required to reach PASS:**

**Fix C1 + C2 (two-line change)** in `typedb_write.rs:27–28`:
```rust
// Before:
("source-document", "document-id"),
("event", "event-id"),

// After:
("source-document", "entity-id"),
("event", "entity-id"),
```

**Fix C3 (7-line change)** in `typedb_write.rs` — add `, links` before each role-player group in the 7 delete match patterns:
```
// Before (TypeDB 2.x — lines 504, 517, 530, 543, 556, 569, 582):
$link isa theory-evidence-link (theory: $t);

// After (TypeDB 3.x):
$link isa theory-evidence-link, links (theory: $t);
```
Apply the same `, links` addition to all 7 occurrences.

Warnings W1–W3 are improvements that can be addressed in block-4e or a follow-up task.
