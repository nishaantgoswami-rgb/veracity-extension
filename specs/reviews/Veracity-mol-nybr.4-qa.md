## QA Review: Block 3d — Per-Table Transformers

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **C1 — entity_links.rs:141-145: Malformed TypeQL when `source_location` is non-empty**
  The `source_location_attr` string (`"has source-location \"...\",\n    "`) is **prepended** to
  `provenance_insert`, which already starts with `(evidenced-claim: $l, source: $doc) isa provenance`.
  The resulting insert clause starts with `has source-location` before the relation declaration —
  invalid TypeQL syntax. TypeDB will reject this at runtime for every provenance row that has a
  non-empty `source_location`.

  Produced (wrong):
  ```
  insert
    has source-location "paragraph 3",
    (evidenced-claim: $l, source: $doc) isa provenance,
    has extraction-method "llm", ...
  ```

  Expected (spec):
  ```
  insert
    (evidenced-claim: $l, source: $doc) isa provenance,
    has source-location "paragraph 3",
    has extraction-method "llm", ...
  ```

  Fix: place `source-location` as an inline conditional inside the format string, not prepended.
  The W2 inner-review fix only added the empty-string guard; it introduced this ordering bug.

  **Note:** `test_provenance_typeql` does NOT exercise this code path — it hardcodes
  `source-location` inside the format string rather than using the production logic.

- [ ] **C2 — claims.rs:107 + acceptance criterion: Missing PendingQueue for deferred claim-about**
  The spec and acceptance criteria both require:
  > `claim-about` op is placed in pending queue when subject entity is not found in PG join

  The implementation silently drops Op 3 when `resolved_entity_id` is `None` (`if let Some(...)`
  branch at line 107). No `PendingQueue` type exists anywhere in the codebase. This means
  `claim-about` relations are permanently lost whenever a claim subject hasn't been extracted
  yet, which is the common case for cross-batch dependencies.

---

### Warnings (should fix)

- [ ] **W1 — mod.rs:431: `todo!()` panics at runtime**
  `lifecycle::transform_lifecycle` uses `todo!()` which panics if `lifecycle_transition` events
  arrive. Should return a structured error (like the `deletes` handler does) so the consumer
  can DLQ the event without crashing the worker.

- [ ] **W2 — entity_links.rs:16: f32 confidence may produce imprecise TypeQL**
  The schema declares `attribute confidence value double;` (64-bit). The PG column is `REAL`
  (32-bit, stored as Rust `f32`). Formatting `f32` with `{}` can yield values like `0.8500001`
  due to float32 representation error, producing a slightly different double in TypeDB than
  intended. Cast to `f64` before formatting: `row.confidence as f64`.

- [ ] **W3 — Inner review W1 not addressed: double semicolons in claims.rs test helpers**
  claims.rs:157, 200, 224 — insert_clause already ends with `;` in test helper format strings,
  and then `format!("{}\ninsert\n  {};", match_clause, insert_clause)` appends another `;`.
  Production code (line 70) is correct; test helpers are not.

---

### Spec Compliance

- [x] `articles -> source-document` inserts correct TypeDB attributes; nullable columns omitted when NULL: **MET** — author, published_at, source_feed all guarded with `if let Some`.
- [x] `extracted_entities` maps to correct TypeDB subtypes: **MET** — all 5 canonical types + extracted-entity fallback correct.
- [x] Unknown `entity_type` produces `extracted-entity` with `has entity-type`: **MET** — `map_entity_type` returns `("extracted-entity", true)` for unknown values.
- [x] `claims` produces three TypeqlOp entries (claim entity, claim-source, claim-about): **PARTIALLY MET** — Op 1 (claim entity) and Op 2 (claim-source) are always generated. Op 3 (claim-about) is only generated when `resolved_entity_id` is Some; when None, Op 3 is silently dropped rather than placed in a PendingQueue (C2).
- [ ] `claim-about` op placed in pending queue when subject entity not found: **NOT MET** — see C2.
- [x] `entity_links` produces two TypeqlOp entries: **MET** — Op 1 (entity-link) always produced; Op 2 (provenance) produced only when `article_id` is non-null, matching spec.
- [x] Typed entity-link subtypes (`affiliation`, `funding`, etc.) used when link_type matches: **MET** — `map_link_type` covers all 7 typed subtypes; `extracted-link` fallback correct.
- [x] `workspaces` produces workspace anchor node with `workspace-id` and `user-id`: **MET** — minimal insert matches spec exactly.
- [x] All inserts use idempotent `not { ... }` guard on the `@key` attribute: **MET** — articles guard on `entity-id @key`; entities on `entity-id @key`; claims on `claim-id @key`; entity_links on `link-id @key`; workspaces on `workspace-id @key`.
- [x] Datetime values formatted as ISO 8601 UTC without timezone offset: **MET** — `format_typedb_datetime` produces `%Y-%m-%dT%H:%M:%S`, tested.
- [x] Every TypeDB insert includes `has user-id`: **MET** — enforced by each transformer.
- [x] All user-controlled strings escaped via `escape_typeql_string()`: **MET** — user_id, url, title, author, name, aliases, claim_text, entity_type, link_type, extraction_method, source_location all escaped.
- [x] Unit test: article INSERT → correct TypeQL: **MET** — `test_article_typeql_structure`.
- [x] Unit test: person entity INSERT → correct TypeQL: **MET** — `test_person_entity_typeql`.
- [x] Unit test: claim INSERT (3 ops, correct layers): **PARTIALLY MET** — structure tested but Op 3 is not tested in the deferred/None path; the three-ops test (`test_claim_three_ops_structure`) only constructs match clauses manually, not actual ops.
- [ ] Unit test: entity_link INSERT (2 ops, correct layers): **PARTIALLY MET** — `test_entity_link_two_ops_structure` exists but does NOT exercise the production `transform_links` code path. `test_provenance_typeql` does not exercise the buggy source_location code path (C1).

---

### Architecture Notes

- **Dispatch correctness**: `mod.rs` correctly routes `articles_inserted` → articles, `extraction_batch_ready/{extracted_entities,claims,entity_links}` → respective modules, `workspaces_inserted` → workspaces. Unknown event types log a warning and return empty, which is appropriate.
- **Deferred `lifecycle_transition` / delete handlers**: Marked as Block 3e scope. The `deletes` handler returns a proper error; the `lifecycle` handler will panic (W1). Both are clearly labeled with block attribution.
- **topo_sort**: Passes all 6 tests. Entity-link ops correctly set `layer=1` with entity deps; provenance ops correctly set `layer=2` with entity-link + source-doc deps.
- **Multi-tenancy**: All transformers enforce `user-id` in the insert. User resolution errors return `CdcError::MissingUserId` rather than emitting empty strings — correct.
- **Schema alignment**: All entity types, relation types, role names, and attribute names match `veracity-schema.tql`. The `claim` entity is not a subtype of `evidence-entity` (correct per schema). The `entity-link` hierarchy (abstract + typed subtypes) is correctly modeled.
- **`claim_date` column**: EXISTS in PG schema (schema.sql:34 — `claim_date TIMESTAMPTZ`). The spec table description was incomplete but the query and `ClaimRow` struct are correct.
- **C1 confirmed present**: The `source_location_attr` prepend was introduced by the W2 inner-review fix (commit 20f84ec "Fix: W2 - source_location empty string handling"). The empty-string guard is correct; the ordering is wrong.

---

### Build & Test Summary

| Check | Status |
|-------|--------|
| `cargo check -p cdc-worker` | ✅ Pass |
| `cargo test -p cdc-worker` (74 tests) | ✅ 74/74 Pass |
| TypeDB 3.x syntax | ⚠️ C1: malformed when source_location non-empty |
| Multi-tenancy (user_id) | ✅ Enforced |
| Idempotency guards | ✅ Present on all entities/relations |
| Dependency layers | ✅ Correct |
| Null handling | ✅ Correct |
| String escaping | ✅ Applied |
| Datetime formatting | ✅ ISO 8601 |
| Spec: PendingQueue for deferred claim-about | ❌ Not implemented |
