## Review: Block 3e — Lifecycle Transitions & Delete Propagation

### Status: PASS

---

### Critical Issues (must fix)

- [x] **FIXED: Multi-tenancy gap: retracted transition missing user-id on actor** (`lifecycle.rs:237-243`): Added `has user-id` constraint on the actor (source-document) in the retracted transition match clause, matching the pattern used in other transitions.

---

### Warnings (should fix)

None.

---

### Previously Fixed Issues (verified)

- [x] **Wrong target role in `retracted` transition** (`lifecycle.rs:249`): Now correctly uses `"retracted-evidence"` role
- [x] **SQL injection in `mark_deletes_processed`** (`deletes.rs`): Uses parameterized `WHERE id = ANY($1::bigint[])` with array bind
- [x] **Lifecycle events not bypassing batch accumulation** (`mod.rs`): Now has `event_bypasses_batching()` function and lifecycle events go to `immediate_ops`
- [x] **Missing multi-tenancy in lifecycle match clauses** (non-retracted cases at lines 288-295): Match clauses now include `has user-id` on both actor and target
- [x] **`staging_id` parameter unused** (`lifecycle.rs:105`): Prefixed with `_staging_id`
- [x] **Hard delete entity delete clause** (`deletes.rs`): Uses `"$e;"` which is TypeDB 3.x compliant
- [x] **Schema role validation** (`lifecycle.rs:156-180`): Validation in place for claim/entity-link role restrictions (verified against schema)
- [x] **`with_produces` on soft delete** (`deletes.rs`): Now correctly uses `with_dependency`

---

### Unit Test Verification

- [x] **Test `test_transform_lifecycle_event_produces_two_ops_negated`** exists and passes - verifies 2 ops returned with relation insert and state update
- [x] **Test `test_transform_lifecycle_event_retracted_uses_source_document`** exists and passes - verifies retracted transition uses source-document actor
- [x] **Test `test_hard_delete_relation_first`** exists and passes - verifies hard delete produces relation delete before entity delete
- [x] **All 32 tests pass** (`cargo test -p cdc-worker`)
- [x] **Code compiles without warnings** (`cargo clippy -p cdc-worker -- -D warnings`)

---

### Notes

- **GDPR purge architecture**: The verification logic (count queries + user_purge_log write) correctly belongs in the consumer layer, not the transformer. The transformer provides `generate_relation_verification_query`, `generate_entity_verification_query`, and `create_user_purge_plan` - these are consumed by the CDC worker which executes verification and logs completion.
- **Schema validation**: Verified against `veracity-schema.tql` - the role restrictions for claims and entity-links are correctly implemented
- **TypeDB 3.x syntax**: All queries use correct 3.x syntax (`match...insert`, `$e;` for delete)
- **String escaping**: All user-controlled strings properly escaped via `escape_typeql_string()`
- **Error handling**: Uses `thiserror`-derived `CdcError` throughout - no string errors
- **No SQL/TypeQL injection**: Parameterized queries used for PG, escaped strings for TypeQL

---

### Summary

The implementation is solid with one critical multi-tenancy fix needed for the `retracted` transition. Once fixed, all acceptance criteria should be met. The test coverage is comprehensive and the architecture follows the expected patterns.
