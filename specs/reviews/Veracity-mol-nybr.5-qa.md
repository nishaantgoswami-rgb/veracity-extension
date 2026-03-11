## QA Review: Block 3e — Lifecycle Transitions & Delete Propagation

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix before merge)

- [ ] **Schema violation: `claim` allowed as retraction target** (`lifecycle.rs:162-164`)

  The validation `match` allows `(TransitionType::Retracted, TypedbRefKind::Claim) => true`, but
  `claim` does NOT play `retraction:retracted-evidence` in the schema. Schema evidence:
  - `evidence-entity @abstract` plays `retraction:retracted-evidence` (schema line 165)
  - `claim` entity plays only `supersession:*` and `negation:*` roles (schema lines 235-238)
  - `entity-link` plays only `supersession:*` and `negation:*` roles (schema lines 272-275)

  If a lifecycle event with `transition_type="retracted"` and `target_claim_id` set reaches this
  code, validation passes, but the generated TypeQL will be rejected by TypeDB at runtime:
  ```typeql
  (retracting-source: $actor, retracted-evidence: $target) isa retraction, ...
  -- where $target matched as `claim` -- TypeDB type error: claim doesn't play retracted-evidence
  ```
  The fix: change `(TransitionType::Retracted, TypedbRefKind::Claim) => true` to `false`.
  The inner review incorrectly marked schema role validation as verified.

---

### Warnings (should fix)

- [ ] **Unescaped `user_id_str` in insert clauses** (`lifecycle.rs:257`, `lifecycle.rs:317`)

  The insert clause uses `user_id_str` (raw UUID string) instead of `escaped_user_id`. UUIDs
  contain only hex chars and hyphens so there is no security risk, but the spec acceptance
  criterion explicitly states: "All string values in lifecycle ops are escaped via
  `escape_typeql_string()`." The match clauses correctly use `escaped_user_id`, making this
  inconsistent. Fix: replace `user_id_str` with `escaped_user_id` in both insert clause `format!`
  calls.

- [ ] **Relation delete clause uses potentially outdated TypeDB syntax** (`deletes.rs:210, 239, 305`)

  Entity deletes use `"$e;"` (TypeDB 3.x syntax per QA instruction: `delete $var;`), but relation
  deletes use `"$rel isa relation;"` (old `delete $var isa type;` syntax). QA checklist
  explicitly states: "TypeDB 3.x syntax: `delete $var;` (not `delete $var isa type;`)". The spec's
  own TypeQL patterns show the old syntax, suggesting the spec patterns predate the 3.x migration.
  Fix: change `"$rel isa relation;"` to `"$rel;"` in hard-delete step 1 and GDPR purge step 1.

- [ ] **Soft delete sets `is_delete = true` via `.as_delete()`** (`deletes.rs:177`)

  Spec criterion says "Hard delete sets `is_delete = true` on ops." It does NOT say soft delete
  should. A soft delete is a match-delete-insert update of `lifecycle-state`, not a structural
  deletion. The `.as_delete()` call forces `is_delete = true` after `.with_insert()` already set
  it to `false`. May cause incorrect topological sort ordering. Remove `.as_delete()` from the
  soft-delete chain, or document explicitly why this is intentional.

---

### Spec Compliance

- [x] **Lifecycle transitions produce correct TypeDB relation inserts for all 5 transition types**: MET — negation, retraction, supersession, fabrication-marker, recontextualization all have correct TypeQL patterns verified by tests.
- [x] **Lifecycle state update uses match-delete-insert pattern**: MET — `with_delete` + `with_insert` builder chain used in both branches.
- [x] **`retracted` transition correctly uses `source-document` for the actor**: MET — `actor_type = "source-document"`, `actor_key_attr = "document-id"` at lifecycle.rs:199-203.
- [ ] **Target resolution handles entity, claim, and link targets correctly**: PARTIAL — entity and link targets work correctly. Claim targets pass validation but will fail at TypeDB for `Retracted` (critical issue above). Claim targets for `Negated` and `Superseded` are schema-correct.
- [x] **Lifecycle events bypass batch accumulation**: MET — `event_bypasses_batching()` returns true for `"lifecycle_transition"` at mod.rs:391-393; events go to `immediate_ops` in `transform()`.
- [x] **Soft delete updates `lifecycle-state` to `"deleted"` for entities, claims, and links**: MET — `deletes.rs:149-178` handles all three entity types.
- [x] **Hard delete issues relation cascade before entity delete**: MET — `transform_hard_delete` returns `[rel_delete_op, entity_delete_op]` in correct order.
- [x] **Hard delete sets `is_delete = true` on ops**: MET — both ops call `.as_delete()`.
- [x] **GDPR account purge deletes relations before entities and runs verification count**: MET — `create_user_purge_plan` produces relation ops before entity ops; verification queries provided in `UserPurgePlan`.
- [x] **Delete log rows marked `processed = TRUE` only after TypeDB commit**: MET — `mark_deletes_processed` is a separate function called by the consumer layer after TypeDB commit; transformer does not call it.
- [ ] **All string values escaped via `escape_typeql_string()`**: PARTIAL — most strings escaped; `user_id_str` in insert clauses unescaped (see warning).
- [x] **Unit test: hard delete produces relation delete before entity delete**: MET — `test_hard_delete_relation_first` verifies order and clauses.
- [x] **Unit test: lifecycle transition produces both relation insert and state update ops**: MET — `test_transform_lifecycle_event_produces_two_ops_negated` fully verifies 2-op structure.

---

### Architecture Notes

- **GDPR verification architecture**: The `UserPurgePlan` struct + verification queries approach is clean; the consumer layer owns retry/verification logic, transformer provides the building blocks. Correct separation of concerns.
- **`todo!()` stubs in mod.rs**: `articles::transform_article`, `entities::transform_entities`, `claims::transform_claims`, `entity_links::transform_links`, `workspaces::transform_workspace` all panic with `todo!()`. These are for Block 3d and are intentional placeholders, not regressions.
- **`cargo check` and all 60 tests pass**: No compilation errors or test failures.
- **Delete processing protocol**: The 2-step "TypeDB commit → then mark processed" protocol is correctly implemented at the architectural level (transformer does not touch `cdc_delete_log.processed`).
- **Multi-tenancy**: Lifecycle match clauses include `has user-id` on both actor and target. Soft delete match clauses do not include user-id, but `entity-id` is `@key` (unique), so no cross-user data leakage is possible.

---

### Fix Summary

Two changes required before merge:

1. `lifecycle.rs:164` — Change `(TransitionType::Retracted, TypedbRefKind::Claim) => true` to `false`
2. `lifecycle.rs:257, 317` — Change `user_id_str` → `escaped_user_id` in insert clause `format!` calls

Two warnings worth addressing but not blocking:

3. `deletes.rs:210, 239, 305` — Change `"$rel isa relation;"` → `"$rel;"` for TypeDB 3.x consistency
4. `deletes.rs:177` — Remove or justify `.as_delete()` on soft delete ops
