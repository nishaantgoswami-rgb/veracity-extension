## QA Review: Block 3d — Per-Table Transformers (Second Pass)

### Status: PASS

---

### Critical Issues (must fix before merge)

None. All critical issues from the first QA pass have been resolved.

---

### Warnings (should fix)

None. All warnings from the first QA pass have been resolved.

---

### Resolution of Previous Issues

**C1 — entity_links.rs: Malformed TypeQL when `source_location` is non-empty**
FIXED. `entity_links.rs:119-137`: `source_location_fragment` is now injected inside the
`provenance_insert` format string, after the relation declaration. The resulting TypeQL
correctly starts with `(evidenced-claim: $l, source: $doc) isa provenance,` and places
`has source-location` after it. Two new regression tests added:
- `test_provenance_source_location_ordering` (lines 369-403): asserts `rel_pos < src_pos`
- `test_provenance_no_source_location` (lines 405-431): asserts empty string case starts correctly

**C2 — claims.rs: Missing PendingQueue for deferred claim-about**
FIXED. `mod.rs:217-225` defines `PendingOp { op, dependency_key, created_at }`.
`mod.rs:234` adds `pending_ops: Vec<PendingOp>` to `TransformedBatch`. `claims.rs:25`
changes return type to `(Vec<TypeqlOp>, Vec<PendingOp>)`. When `resolved_entity_id` is
None (lines 112-120), a `PendingOp` is constructed with
`dependency_key: "entity:<subject>"` and pushed to `pending_ops` instead of dropped.
Two new tests cover both paths: `test_claim_about_deferred_to_pending_queue` and
`test_claim_about_resolved_goes_to_ops` (lines 274-355).

**W1 — mod.rs: `todo!()` panics at runtime**
FIXED. `mod.rs:452-467`: `lifecycle::transform_lifecycle` now returns
`Err(CdcError::Transformation { ... })` with message "Block 3e" attribution, matching
the same pattern as `deletes::transform_delete`. Worker will DLQ the event without panic.

**W2 — entity_links.rs: f32 confidence precision**
FIXED. `entity_links.rs:135`: `row.confidence as f64` cast applied before format.
Comment at line 120 notes both C1 and W2 fixes together.

**W3 — claims.rs: double semicolons in test helpers**
FIXED. All test helpers in claims.rs now use `insert_clause` values without trailing `;`,
relying on the `format!("{}\ninsert\n  {};", ...)` wrapper to provide the single trailing
semicolon. Lines 176-184, 219-223, 243-245 all verified.

---

### Spec Compliance

- [x] `articles -> source-document` inserts correct TypeDB attributes; nullable columns omitted when NULL: **MET** — author, published_at, source_feed guarded with `if let Some`.
- [x] `extracted_entities` maps to correct TypeDB subtypes: **MET** — all 5 canonical types + extracted-entity fallback correct.
- [x] Unknown `entity_type` produces `extracted-entity` with `has entity-type`: **MET** — `map_entity_type` returns `("extracted-entity", true)` for unknown values.
- [x] `claims` produces three TypeqlOp entries (claim entity, claim-source, claim-about): **MET** — all three ops produced unconditionally; Op 3 goes to pending_ops when unresolved.
- [x] `claim-about` op placed in pending queue when subject entity not found: **MET** — `PendingOp` with `dependency_key: "entity:<subject>"` stored in pending_ops.
- [x] `entity_links` produces two TypeqlOp entries (extracted-link and provenance): **MET** — Op 1 always produced; Op 2 only when `article_id` is non-null.
- [x] Typed entity-link subtypes used when `link_type` matches: **MET** — `map_link_type` covers all 7 typed subtypes; `extracted-link` fallback correct.
- [x] `workspaces` produces workspace anchor node with `workspace-id` and `user-id`: **MET** — minimal insert matches spec exactly.
- [x] All inserts use idempotent `not { ... }` guard on the `@key` attribute: **MET** — articles on `entity-id`, entities on `entity-id`, claims on `claim-id`, entity_links on `link-id`, workspaces on `workspace-id`.
- [x] Datetime values formatted as ISO 8601 UTC without timezone offset: **MET** — `format_typedb_datetime` produces `%Y-%m-%dT%H:%M:%S`, tested.
- [x] Every TypeDB insert includes `has user-id`: **MET** — enforced by each transformer; errors on NULL user_id rather than emitting empty string.
- [x] All user-controlled strings escaped via `escape_typeql_string()`: **MET** — url, title, author, name, aliases, description, entity_type, claim_text, link_type, extraction_method, source_location all escaped.
- [x] Unit test: article INSERT → correct TypeQL: **MET** — `test_article_typeql_structure`.
- [x] Unit test: person entity INSERT → correct TypeQL: **MET** — `test_person_entity_typeql`.
- [x] Unit test: claim INSERT (3 ops, correct layers): **MET** — structure + hearsay + deferred path all tested.
- [x] Unit test: entity_link INSERT (2 ops, correct layers): **MET** — map tests, typed/untyped paths, provenance ordering tests all present.

---

### Architecture Notes

- **PendingOp dependency_key format**: Implementation uses `"entity:<subject>"` while spec mentions `"entity_name:<subject>"`. Minor naming discrepancy; consumer is future work (Block 3e+) and can align there. Not a correctness issue at this scope.
- **Placeholder entity-id in deferred TypeQL**: Deferred claim-about ops embed `__pending__:<subject>` as the entity-id literal. The consumer must rewrite this when retrying. Acceptable — consumer logic is out of scope for Block 3d.
- **Dispatch correctness**: `mod.rs` correctly routes all 5 event types. Unknown types log a warning and return empty — appropriate behavior.
- **78/78 tests pass** (4 new tests added this pass).
- **Schema alignment**: All entity types, relation types, role names, and attribute names match `veracity-schema.tql`. Verified entity-id @key guard, claim hierarchy, evidence-entity subtypes, entity-link subtypes.

---

### Build & Test Summary

| Check | Status |
|-------|--------|
| `cargo check -p cdc-worker` | ✅ Pass |
| `cargo test -p cdc-worker` (78 tests) | ✅ 78/78 Pass |
| C1: TypeQL source-location ordering | ✅ Fixed + regression tests added |
| C2: PendingQueue for deferred claim-about | ✅ Fixed + tests added |
| W1: lifecycle todo!() panic | ✅ Fixed (returns structured error) |
| W2: f32 confidence precision | ✅ Fixed (cast to f64) |
| W3: double semicolons in test helpers | ✅ Fixed |
| Multi-tenancy (user_id) | ✅ Enforced on all entities/relations |
| Idempotency guards | ✅ Present on all inserts |
| Dependency layers | ✅ Correct (0/1/2) |
| Null handling | ✅ Correct |
| String escaping | ✅ Applied |
| Datetime formatting | ✅ ISO 8601 |
