## Review: Block 3e — Lifecycle Transitions & Delete Propagation

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **Missing unit test: `transform_lifecycle` produces relation insert + state update** (`lifecycle.rs`): Acceptance criterion requires *"Unit test: lifecycle transition produces both relation insert and state update ops."* The existing test `test_lifecycle_produces_two_ops` only validates the `LifecycleEvent` struct has required fields - it does NOT call `transform_lifecycle` or verify the actual TypeQL output. Need a test that calls `transform_lifecycle` with a mock PG pool (or unit test the generated ops in isolation) and asserts:
  - Two ops are returned
  - Op1 is an insert with the correct lifecycle relation
  - Op2 uses match-delete-insert pattern to update lifecycle-state

- [ ] **GDPR purge missing verification count and `user_purge_log` write** (`deletes.rs:234-251`): The spec requires: (1) a verification count query after each purge step, (2) retry if count is non-zero, and (3) a row written to `user_purge_log` on success. `transform_user_purge` returns only two `TypeqlOp`s with no verification logic. The helper functions `generate_relation_verification_query` and `generate_entity_verification_query` exist but are not called by the purge logic. The `write_user_purge_log` function exists but is not invoked. These verification steps need to be integrated into the consumer flow (likely in the CDC worker, not just the transformer).

---

### Warnings (should fix)

- [ ] **UUID values interpolated without `escape_typeql_string`** (`lifecycle.rs:121, 125, 130`): The `target_id` variable at lines 121-136 is assigned using `escape_typeql_string(&target_id.to_string())`, but looking at lines 233-236 and similar code, the `target_id` appears to be used without escaping in some match clauses. Verify all UUID strings in lifecycle ops are escaped via `escape_typeql_string()` per the acceptance criterion.

---

### Previously Fixed Issues (verified)

- [x] **Wrong target role in `retracted` transition** (`lifecycle.rs:241`): Now correctly uses `"retracted-evidence"` role (see comment "FIXED: Always use 'retracted-evidence' role")
- [x] **SQL injection in `mark_deletes_processed`** (`deletes.rs:97-101`): Now uses parameterized `WHERE id = ANY($1::bigint[])` with array bind
- [x] **Lifecycle events not bypassing batch accumulation** (`mod.rs:388-416`): Now has `event_bypasses_batching()` function and lifecycle events go to `immediate_ops`
- [x] **Missing multi-tenancy in lifecycle match clauses** (`lifecycle.rs:278-288`): Match clauses now include `has user-id` on both actor and target
- [x] **`staging_id` parameter unused** (`lifecycle.rs:105`): Now prefixed with `_staging_id`
- [x] **Hard delete entity delete clause** (`deletes.rs:218`): Now uses `"$e;"` which is TypeDB 3.x compliant
- [x] **Schema role validation** (`lifecycle.rs:149-180`): Validation now in place for claim/entity-link role restrictions
- [x] **`with_produces` on soft delete** (`deletes.rs:177-179`): Now correctly uses `with_dependency`

---

### Notes

- All 53 unit tests pass (`cargo test -p cdc-worker`)
- Code compiles without warnings (`cargo clippy -p cdc-worker -- -D warnings`)
- Error handling uses `thiserror`-derived `CdcError` throughout - no string errors
- No hardcoded credentials or SQL/TypeQL injection risks detected
