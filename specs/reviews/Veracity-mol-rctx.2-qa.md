## QA Review: Block 4b — TypeDB Read Queries

### Status: NEEDS_CHANGES

> **Final QA pass (2026-03-12, second independent pass)**: Both critical issues confirmed present in current code by independent review. `cargo check` passes (46 warnings, 0 errors). Architecture and security model are sound. Two surgical line-level fixes required before merge. One additional architectural risk identified (fetch query JSON key structure).

Two critical bugs remain unresolved from the previous review cycle. Both are identified precisely, small in scope, and fixable without redesign. The overall architecture and approach are sound.

---

### Critical Issues (must fix before merge)

- [ ] **4.8 — Invalid TypeQL syntax + wrong method** (`typedb_queries.rs:473–481`)

  The implementation calls `fetch_query()` with `"let $result in detect_single_point_of_origin(\"...\");"` as the match pattern. This is invalid on two levels:

  1. **Syntax**: `let $result in func()` is TypeDB 2.x. TypeDB 3.x uses `let $result = func()`. The generated TypeQL will be rejected by the server at runtime.
  2. **Wrong method**: The spec acceptance criterion requires `function_call()`. The existing `query.rs:145–148` implementation generates the correct syntax: `match\nlet $result = detect_single_point_of_origin(<args>);`

  The function signature in `veracity-functions.tql:114` is `fun detect_single_point_of_origin($uid: string)` — a string parameter — so `function_call("detect_single_point_of_origin", &[user_id])` is exactly correct.

  **Fix:**
  ```rust
  let query = QueryBuilder::for_user_result(user_id)
      .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?
      .function_call("detect_single_point_of_origin", &[&format!("\"{}\"", user_id)]);
  ```
  The result type is `{ claim, source-document }` so deserialize by fetching `claim-id` and `document-id` from the result rows.

  **Root cause of stall**: The reviewer in prior cycles focused on architectural correctness of the approach rather than running the actual generated TypeQL string through the query.rs `function_call()` implementation. The fix is one line.

- [ ] **4.11 — Wrong variable names in match_query row access** (`typedb_queries.rs:629–632`)

  `match_query` returns `ConceptRowStream`. In `concept_row_to_json()` (`types.rs:97–109`), rows are keyed by **variable name** from `get_column_names()` — not by attribute name.

  The query at lines 613–618 binds: `has document-id $docid` and `has publisher $pub`.

  The column names in the result are: `link`, `prov`, `src`, `uid`, `docid`, `pub`.

  But the code accesses:
  - `row.get_string("document-id")` → key `"document-id"` does not exist → always `None`
  - `row.get_string("publisher")` → key `"publisher"` does not exist → always `None`

  Result: `source_document_id` and `publisher` are always `None` regardless of data.

  **Fix:** Change to `row.get_string("docid")` and `row.get_string("pub")`.

  *Note: This bug does NOT affect fetch_query functions (4.1–4.7, 4.9–4.10) where `ConceptDocument` JSON is keyed by attribute name, not variable name.*

---

### Warnings (should fix but not merge-blocking)

- [ ] **4.9 — Spec acceptance criterion not met** (`typedb_queries.rs:504–554`)

  Spec requires `function_call()`. Implementation uses `fetch_query()` with inline logic replicating `negation_impacted_theories()` from `veracity-functions.tql:322–335`. The reasoning is technically sound: `negation_impacted_theories($negated: evidence-entity)` takes an entity-typed parameter that cannot be passed as a `&str` to `function_call()`. The doc comment acknowledges this explicitly. File a follow-up task.

- [ ] **4.10 — One-directional theory-relationship query** (`typedb_queries.rs:572–574`)

  Query only matches theories in the `primary-theory` role. Symmetric relationship types (e.g., `mutually_exclusive`) stored with the query theory in the `secondary-theory` role are invisible. The `veracity-functions.tql` `detect_shared_evidence` function (line 504–519) documents the exact fix: add an `or` branch matching `(secondary-theory: $t1, primary-theory: $t2)`.

- [ ] **4.3 + 4.5 — Evidence entity not explicitly user-scoped** (`typedb_queries.rs:202–203`, `287`)

  `$ev isa evidence-entity` lacks `has user-id $uid`. Implicit scoping via user-scoped relations is correct, but explicit user-id on all entities is defence-in-depth per the spec's security section. Add `has user-id $uid` to the `$ev` match constraints.

---

### Spec Compliance

- [x] **All 11 functions present**: MET — 4.1–4.11 all implemented
- [ ] **All 11 use `QueryBuilder::for_user(user_id)` for every query**: NOT MET — 4.8 uses `fetch_query()` with fabricated TypeQL instead of `function_call()`
- [x] **Match patterns include `has user-id $uid` on main entities**: PARTIAL — 4.3 and 4.5 miss explicit scoping on `$ev`; all other entities are correctly scoped
- [x] **No raw string interpolation of `user_id`**: MET — all functions use `for_user_result()`; user_id injection only via `QueryBuilder`
- [x] **TypeQL attribute names match schema**: MET — verified against `veracity-schema.tql`; `created-at`, `lifecycle-state`, `theory-id`, `theory-text`, `relationship-type`, `transitioned-at`, `transition-reason`, `qualification`, `publisher`, `document-id` all correct
- [x] **Result structs derive `serde::Serialize` and `Clone`**: MET — all structs in `result_types` module derive both
- [ ] **Functions 4.8 and 4.9 use `function_call()`**: NOT MET — 4.8 uses wrong method with invalid TypeQL; 4.9 has documented architectural reason for deviation
- [x] **No `unwrap()` or `expect()` in production paths**: MET — all fallible operations use `?` with `map_err`; `unwrap_or_default()` only used for non-critical string extraction
- [x] **Doc comments on all public functions and structs**: MET
- [x] **`cargo check -p veracity-api` passes**: MET — 46 warnings (all unused-code, expected for WIP block), zero errors

---

### Architecture Notes

- **Fetch vs match query key access**: Functions using `fetch_query()` (4.1–4.7, 4.10) access rows by attribute name (e.g., `"entity-id"`, `"name"`). Functions using `match_query()` (4.11) must use variable names. Only 4.11 uses `match_query()` and it has the bug described above. This is a systemic distinction that future implementers must be aware of.

- **ARCHITECTURAL RISK — Fetch query JSON key structure**: The TypeDB driver's fetch query response (`ConceptDocumentStream`) uses a nested JSON structure where attributes are nested under the entity/relation variable key (e.g., the TypeQL `$e: entity-id, name` produces `{"e": {"entity-id": [{"value": "..."}], "name": [{"value": "..."}]}}`). The current `QueryRow::from_document()` implementation calls `doc.into_json()` then `json_to_value()` which recursively converts the `JSON` type to `serde_json::Value`. If the TypeDB driver preserves the nested structure, then `row.get_string("entity-id")` would look for a top-level `"entity-id"` key which does not exist — it would be nested under `"e"`. This could cause all fetch-based functions (4.1–4.7, 4.10) to silently return `unwrap_or_default()` values. **This risk cannot be confirmed from static analysis alone** — it requires either (a) a live TypeDB integration test, or (b) review of how the TypeDB 3.8.1 driver serializes `ConceptDocument` to `JSON`. If confirmed, this would be a critical issue affecting all 10 fetch-based functions. The existing `get_nested()` helper method on `QueryRow` suggests the implementer was aware of this nesting pattern.

- **`entity-link` is `@abstract`**: The 4.2 query correctly uses `$link isa entity-link` for polymorphic matching across all subtypes. `link-type` is owned only by `extracted-link` — for typed subtypes it will be absent from fetch results, which is the correct behavior.

- **Schema vs spec table discrepancies**: The spec's entity type list uses names not present in the schema (`research-workspace` → `workspace`, `citation-link` → `citation`). The implementation correctly uses the actual schema names. The spec table is inaccurate; schema is authoritative.

- **`first-seen`/`last-seen` fields**: Schema has no `first-seen` or `last-seen` attributes. `EntityResult.first_seen` is mapped from `created-at`; `last_seen` is always `None`. This is pragmatically acceptable given the schema is the source of truth.

- **`QueryRouter::new()` is still `todo!()`**: Pre-existing from Block 4a, explicitly in scope for Block 4c. Not a Block 4b issue.

- **`mod.rs` stall note**: The `QueryRouter::new()` todo comment incorrectly says "will be implemented in block-4b". Block 4b is query functions only; Block 4c is wiring. Minor, cosmetic.

---

### Fix Surface

Both critical fixes are surgical and confined to `typedb_queries.rs`:
- Line 475: Replace `fetch_query(...)` with `function_call(...)` for 4.8
- Lines 630–631: Replace `"document-id"` with `"docid"`, `"publisher"` with `"pub"` for 4.11

No architectural changes required. All other code is correct.
