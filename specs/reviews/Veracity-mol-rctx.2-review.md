## Review: Block 4b — TypeDB Read Queries (Iteration 2)

### Status: NEEDS_CHANGES

Reviewed against `specs/kg-implementation/block-4b-typedb-reads.md`, `docs/design/query-router.md` §4.1–4.11, `schemas/typedb/veracity-schema.tql`, and `schemas/typedb/veracity-functions.tql`.

---

### Critical Issues (must fix)

- [ ] **C-1: Systemic invalid TypeQL syntax — `links` keyword used for role constraints**
  `crates/api/src/query_router/typedb_queries.rs` lines 152, 194, 274, 360, 363, 371, 490, 530
  The pattern `$rel isa relation-type, links (role: $var)` is not valid TypeDB 3.x TypeQL. Neither `veracity-functions.tql` nor the design doc templates use `links` as a keyword. Correct syntax places role constraints inline before `isa`: `$rel (role: $var) isa relation-type;` or separates them as a second constraint: `$rel isa relation-type; $rel (role: $var);`. This affects 6 of 11 query functions (4.2, 4.3, 4.5, 4.7, 4.10, 4.11) — all will fail at query parse time.

- [ ] **C-2: 4.2 unidirectional relationship traversal — missing half of all results**
  `crates/api/src/query_router/typedb_queries.rs:152`
  `fetch_direct_relationships` only matches `(subject: $e, object: $other)`. The design doc template (§4.2) requires both directions: `{ $link (subject: $e, object: $other) or $link (object: $e, subject: $other); }`. Any `entity-link` where the queried entity plays `object` is silently dropped.

- [ ] **C-3: `$other` entity missing `has user-id $uid` — cross-user data leak (from iteration 1, not fixed)**
  `crates/api/src/query_router/typedb_queries.rs:153`
  In `fetch_direct_relationships`, `$other` has no user-id constraint. A link scoped to the correct user can still expose an entity from another user's data if entity-ids overlap. Fix: add `$other isa evidence-entity, has user-id $uid, has entity-id $other_id, has name $other_name;`.

- [ ] **C-4: Lifecycle relations `$tr` missing `has user-id $uid` (from iteration 1, not fixed)**
  `crates/api/src/query_router/typedb_queries.rs:315–320`
  In `fetch_evidence_lifecycle`, all five lifecycle relation types (`supersession`, `negation`, `retraction`, `fabrication-marker`, `recontextualization`) own `user-id` per schema but are not user-scoped in the query. Fix: add `has user-id $uid` to each branch of the OR.

- [ ] **C-5: 4.8 — `SinglePointOfOriginResult` struct does not match function return type**
  `crates/api/src/query_router/typedb_queries.rs:414–441`
  `detect_single_point_of_origin($uid: string)` returns `{ claim, source-document }`. The implementation struct has `link_id: String, is_single_origin: bool` (hardcoded `true`) — neither field corresponds to the function's output. `row.get_string("link-id")` will always return `None` since `claim` has `claim-id` not `link-id`. Requires redesigning the result struct and row parsing to match `{claim-id, document-id}`.

- [ ] **C-6: 4.9 — `negation_impacted_theories` takes `evidence-entity`, not string args**
  `crates/api/src/query_router/typedb_queries.rs:455–456`
  `fun negation_impacted_theories($negated: evidence-entity) -> { working-theory }` in `veracity-functions.tql` takes an entity-typed parameter, not a string. Passing `&[negated_entity_id, user_id]` as raw string args is a type mismatch — this call will fail. Additionally, `CascadingNegationResult { blast_radius: i64 }` doesn't match the return type `{ working-theory }`. Either implement via a `match_query` that manually finds the entity then calls the function with a bound variable, or restructure as a fetch query using the existing functions.

- [ ] **C-7: `$t2` missing `has user-id $uid` in `fetch_theory_relationships` (from iteration 1, not fixed)**
  `crates/api/src/query_router/typedb_queries.rs:491`
  `$t2 isa working-theory, has theory-id $t2id, has theory-text $t2text` has no user-id constraint. A theory-relationship scoped to user A can reference a `working-theory` owned by user B if theory-ids collide. Fix: add `has user-id $uid` to the `$t2` pattern.

- [ ] **C-8: 4.7 — ambiguous `document-id` field in depth-2 result parsing**
  `crates/api/src/query_router/typedb_queries.rs:393`
  For `depth >= 2`, both `$cited1` and `$cited2` are fetched with `document-id`. TypeDB FETCH namespaces results by variable — the correct access keys would be `cited1.document-id` and `cited2.document-id` (or equivalent per the driver API), not a bare `"document-id"`. The current `row.get_string("document-id")` is ambiguous and will not correctly build the nested `CitationNode` structure.

---

### Warnings (should fix)

- [ ] **W-1: `$src` missing `has user-id $uid` in `fetch_corroboration_count`**
  `crates/api/src/query_router/typedb_queries.rs:531`
  `source-document` inherits `user-id` from `evidence-entity`. `$src` is unconstrained to the caller's user. Also `$prov` (provenance) owns `user-id` per schema line 357 and is unscoped.

- [ ] **W-2: `entity-type` fetched on abstract `evidence-entity` returns null for most subtypes**
  `crates/api/src/query_router/typedb_queries.rs:116`
  `entity-type` is only owned by `extracted-entity`. For `person`, `organization`, `event`, `geo-location`, `concept`, and `source-document`, this fetch attribute is undefined and will silently return `None`. The design doc (§4.1) uses `isa` variable binding to capture the TypeDB type label instead.

- [ ] **W-3: `fetch_corroboration_count` returns semantically misleading single-document fields**
  `crates/api/src/query_router/typedb_queries.rs:544–554`
  `source_count` counts all matching rows, but `source_document_id` and `publisher` are taken from only the first row. A caller cannot distinguish "1 source" from "5 sources, showing first". Consider returning only `source_count: i64` or restructuring to `Vec<CorroborationSource>`.

- [ ] **W-4: Systemic fetch query deserialization assumptions**
  `crates/api/src/query_router/typedb_queries.rs` — all fetch query functions
  `row.get_string("entity-id")`, `row.get_string("name")`, etc. assume a flat key-value structure in `QueryRow`. TypeDB FETCH results nest attribute values under their variable name. Verify that the `TypeDbPool` driver's `QueryRow::get_string()` flattens the structure automatically — if not, all attribute reads will silently return `None`.

---

### Notes (optional improvements)

- **N-1: `last_seen` always `None` in `EntityResult`** — `evidence-entity` has only `created-at`; the schema has no `last-seen` attribute. The dead field should be removed or documented as a spec-schema discrepancy.

- **N-2: `link-type` null for typed entity-link subtypes** — per schema S-02, `link-type` is owned only by `extracted-link`. All typed subtypes (`affiliation`, `funding`, etc.) will return `None` for `relationship_type`. This is schema-correct but callers should expect sparse data.

- **N-3: `confidence_score` always `None` in `TheoryItem`** — `working-theory` does not own `confidence-score` in the schema. The spec-schema discrepancy should be documented.

- **N-4: `for_user()` panics on invalid UUID input** — All 11 functions use the panicking variant. Prefer `for_user_result()` with `?` propagation for defensive error handling.

- **N-5: `event_type` hardcoded to `"lifecycle_transition"` in `LifecycleEvent`** — Does not distinguish between supersession, negation, retraction, fabrication-marker, and recontextualization. Consider deriving the event type from the matched relation or fetching the TypeDB type label via `isa` variable binding.

- **N-6: `4.6` design doc template does not user-scope `$e`** — The implementation correctly adds `has user-id $uid` to `$e` in `fetch_evidence_lifecycle`. This is an improvement over the design doc template and should be kept.
