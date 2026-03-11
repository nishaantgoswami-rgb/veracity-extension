## QA Review: Block 3e — Lifecycle Transitions & Delete Propagation

### Status: PASS

---

### Previous QA Issues (all fixed, verified)

The prior QA run (`NEEDS_CHANGES`) flagged four issues. All are resolved in the current code:

- [x] **`(TransitionType::Retracted, TypedbRefKind::Claim) => true` schema violation** — Now `false` at `lifecycle.rs:164`. Claim cannot play `retraction:retracted-evidence` per schema; code correctly rejects.
- [x] **Unescaped `user_id_str` in insert clauses** — Both retracted (`lifecycle.rs:257`) and non-retracted (`lifecycle.rs:317`) insert clauses now use `escaped_user_id`.
- [x] **Relation delete clauses used `"$rel isa relation;"` (TypeDB 2.x syntax)** — Now `"$rel;"` in `deletes.rs` for all hard delete and GDPR purge ops. Comments confirm 3.x intent.
- [x] **Soft delete incorrectly had `.as_delete()`** — Removed. Soft delete is a match-delete-insert state update; `is_delete` correctly stays `false`.

---

### Critical Issues (must fix before merge)

None.

---

### Warnings (should fix)

- [ ] **Unescaped UUIDs in delete match clauses** (`deletes.rs:151,163,184,206,213,239,243,306,314`): `entity_id_str` and `user_id_str` are interpolated into TypeQL without `escape_typeql_string()` in `transform_soft_delete`, `transform_hard_delete`, and `transform_user_purge`. The verification query helpers DO escape correctly (`deletes.rs:131,141`). Risk is nil since values are UUIDs (hex + hyphens only), but inconsistent with spec criterion 11. Low priority.

- [ ] **`test_lifecycle_produces_two_ops` is a non-test** (`lifecycle.rs:391-410`): Creates a `LifecycleEvent` and asserts field presence, but never calls `transform_lifecycle_event`. The required spec criterion is met by `test_transform_lifecycle_event_produces_two_ops_negated` (line 631). This test gives false confidence and should be deleted or rewritten to actually exercise the transformer. Low priority.

- [ ] **Verification query syntax `get $rel; count;`** (`deletes.rs:133,141`): TypeDB 3.x may require `match ... count;` rather than `match ... get ...; count;`. Could not verify without running against TypeDB. These queries are passed to the consumer layer and not exercised in unit tests. Should be validated against a live TypeDB 3.8.1 instance. Low priority — does not block this block, belongs to consumer layer integration testing.

---

### Spec Compliance

- [x] **Criterion 1: Lifecycle transitions produce correct TypeDB relation inserts for all 5 transition types** — MET. All five types handled with correct relation names and role names. Verified by `test_transform_lifecycle_event_*` tests for each type.

- [x] **Criterion 2: Lifecycle state update uses match-delete-insert pattern (not monolithic string)** — MET. Op2 uses `TypeqlOp::new(state_match).with_delete(state_delete).with_insert(state_insert)`. `with_insert` sets `is_delete = false`, correctly treating it as a state update.

- [x] **Criterion 3: `retracted` transition correctly uses `source-document` for the actor** — MET. `actor_type = "source-document"`, `actor_key_attr = "document-id"` at `lifecycle.rs:199-203`. Schema confirms `source-document plays retraction:retracting-source`. Test verifies `retracting-source` and `retracted-evidence` roles in generated TypeQL.

- [x] **Criterion 4: Target resolution handles entity, claim, and link targets correctly** — MET. `lifecycle.rs:130-154` resolves priority: `target_entity_id` → `evidence-entity`/`entity-id`, `target_claim_id` → `claim`/`claim-id`, `target_link_id` → `entity-link`/`link-id`. Error on all-NULL.

- [x] **Criterion 5: Lifecycle events bypass batch accumulation (processed immediately)** — MET. `event_bypasses_batching("lifecycle_transition") = true`. Events route to `immediate_ops` not `batched_ops`. Topo sort only applies to batched ops.

- [x] **Criterion 6: Soft delete updates `lifecycle-state` to `"deleted"` for entities, claims, and links** — MET. `transform_soft_delete` handles all three `entity_type` values. Tests for claims and entity-links verify correct TypeDB type and state value.

- [x] **Criterion 7: Hard delete issues relation cascade before entity delete (correct order)** — MET. `transform_hard_delete` returns `[rel_delete_op, entity_delete_op]`. Test asserts op1 match contains `$rel ($e) isa relation`.

- [x] **Criterion 8: Hard delete sets `is_delete = true` on ops** — MET. Both ops use `.as_delete()`. Test asserts `op.is_delete_op()` for both.

- [x] **Criterion 9: GDPR account purge deletes relations before entities and runs verification count** — MET. `create_user_purge_plan` returns relation ops before entity ops; `UserPurgePlan` includes `relation_verification_query` and `entity_verification_query`. Consumer layer owns retry/verification logic (correct separation).

- [x] **Criterion 10: Delete log rows marked `processed = TRUE` only after TypeDB commit succeeds** — MET. `mark_deletes_processed` is a standalone function called by the consumer after TypeDB commit. Parameterized with `WHERE id = ANY($1::bigint[])` (no SQL injection).

- [~] **Criterion 11: All string values in lifecycle ops are escaped via `escape_typeql_string()`** — MOSTLY MET. All `lifecycle.rs` string values are escaped correctly. `deletes.rs` escape inconsistencies are safe (UUID-only values). See Warning 1.

- [x] **Criterion 12: Unit test — hard delete produces relation delete before entity delete** — MET. `test_hard_delete_relation_first` verifies order, `is_delete`, and delete clauses.

- [x] **Criterion 13: Unit test — lifecycle transition produces both relation insert and state update ops** — MET. `test_transform_lifecycle_event_produces_two_ops_negated` calls `transform_lifecycle_event` and asserts 2-op structure with correct content.

---

### Architecture Notes

- **Schema role validation** correctly matches schema: claim plays supersession+negation roles only; entity-link same; evidence-entity plays all. `allowed` guard at `lifecycle.rs:162-177` is schema-accurate. Previously broken (`Claim+Retracted => true`) is now correctly `false`.
- **Multi-tenancy**: Lifecycle match clauses include `has user-id` on both actor and target for all transition types. Delete ops use key attributes (`@key`) eliminating cross-user leakage without explicit user-id filtering.
- **TypeDB 3.x syntax**: All delete clauses use `"$rel;"` and `"$e;"`. Match clauses correctly use `isa <type>` for type-safe matching.
- **`todo!()` stubs**: `articles`, `entities`, `claims`, `entity_links`, `workspaces` transformers in `mod.rs` are Block 3d placeholders. Not regressions.
- **All 60 tests pass. `cargo check` clean.**
