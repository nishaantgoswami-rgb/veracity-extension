## Review: Block 3e — Lifecycle Transitions & Delete Propagation

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **Wrong target role in `retracted` transition** (`lifecycle.rs:199`): The code uses `"asserted-claim"` (a role in `claim-source`) and `"negated-evidence"` (a role in `negation`) as the target role for `retraction`. The schema defines `retraction` with role `retracted-evidence` only. The ternary is incorrect and will cause a TypeDB runtime error.
  ```rust
  // WRONG — neither role exists on retraction:
  if target_ref_kind == TypedbRefKind::Claim { "asserted-claim" } else { "negated-evidence" }
  // CORRECT:
  "retracted-evidence"
  ```

- [ ] **SQL injection in `mark_deletes_processed`** (`deletes.rs:97–103`): Uses string formatting to construct the SQL `WHERE id IN (...)` clause instead of the parameterized `WHERE id = ANY($1::bigint[])` pattern specified in the spec. While i64 integers cannot be SQL-injected in practice, dynamic query construction violates the no-string-interpolation security policy. Use `sqlx::query("... WHERE id = ANY($1::bigint[])")` with a typed array bind.

- [ ] **Lifecycle events not bypassing batch accumulation** (`mod.rs:411–414`): The spec is explicit: *"Lifecycle events bypass batching — they are processed immediately as single-operation transactions. Do not buffer them in the batch accumulator."* The current implementation routes `lifecycle_transition` events through `transform_event` into the shared `all_ops` accumulator, exactly like every other event type. No bypass exists.

- [ ] **Missing multi-tenancy in lifecycle match clauses** (`lifecycle.rs:192–196, 233–236`): The match clauses for all lifecycle transitions match target entities by `entity-id` / `claim-id` / `link-id` only, without scoping to the event's `user_id`. This means a user's lifecycle event could in principle match another user's entity if IDs collide or in a misconfigured multi-tenant deployment. All match clauses should add `has user-id "<user_id>"` on the target variable consistent with the project's multi-tenancy invariant.

- [ ] **Missing unit test: `transform_lifecycle` produces relation insert + state update** (`lifecycle.rs`): Acceptance criterion requires *"Unit test: lifecycle transition produces both relation insert and state update ops."* The only tests in `lifecycle.rs` are enum string round-trips (`test_transition_type_from_str`, `test_transition_type_as_str`). No test exercises `transform_lifecycle` or verifies that two ops are emitted.

- [ ] **GDPR purge missing verification count and `user_purge_log` write** (`deletes.rs:190–208`): The spec requires: (1) a verification count query after each purge step, (2) retry if count is non-zero, and (3) a row written to `user_purge_log` on success. `transform_user_purge` returns only two `TypeqlOp`s with no verification or audit trail.

---

### Warnings (should fix)

- [ ] **`staging_id` parameter unused in `transform_lifecycle`** (`lifecycle.rs:106`): The parameter is declared but never referenced in the function body. Prefix it `_staging_id` or remove it. As-is it generates an `unused_variables` compiler warning.

- [ ] **Hard delete entity delete clause is bare `"$e;"`** (`deletes.rs:174`): The spec shows `"$e isa evidence-entity;"`. TypeDB 3.x requires the type annotation in the delete clause when deleting an entity. The bare `"$e;"` may be interpreted as attribute deletion and will likely cause a runtime error.

- [ ] **UUID values not passed through `escape_typeql_string`** (`lifecycle.rs:121, 125, 130, 192, 234`): The spec acceptance criterion states *"All string values in lifecycle ops are escaped via `escape_typeql_string()`."* UUID strings are interpolated directly. While UUIDs cannot contain TypeQL injection characters, the requirement is absolute and creates an inconsistency that could introduce bugs if the ID source ever changes.

- [ ] **Schema gap: `claim` and `entity-link` do not play all lifecycle roles** (`lifecycle.rs`, schema): Per the schema, `claim` only plays `retraction:retracted-evidence` — it does NOT play `fabrication-marker:fabricated-evidence`, `fabrication-marker:marker-evidence`, `recontextualization:recontextualized-evidence`, or `recontextualization:new-context-evidence`. Similarly, `entity-link` only plays `supersession` and `negation`. The implementation allows `target_claim_id` and `target_link_id` for all five transition types, which will fail at the TypeDB layer for unsupported combinations. Add validation in `transform_lifecycle` to return a `CdcError::Transformation` for invalid combinations, or gate on allowed (type, transition) pairs.

- [ ] **`with_produces` on soft delete semantically misleading** (`deletes.rs:133–134`): A soft delete updates an existing entity — it does not produce a new one. `with_produces` is used here, which sets the `produces` field consumed by topological sort for "what new thing was created." This should be `with_dependency` or nothing. Using `with_produces` could cause incorrect topo-sort behaviour when downstream ops depend on the "produced" reference.

---

### Notes (optional improvements)

- The `transform_lifecycle` function receives `event.batch_id` as `event_id` at the call site (`mod.rs:412`). This is presumably intentional (the publisher encodes the `evidence_lifecycle_events.id` as `batch_id`), but the naming is confusing. A comment at the call site explaining the mapping would help future readers.
- The builder chain `.with_delete(...).with_insert(...).as_delete()` in soft-delete (`deletes.rs:131–135`) is confusing: `with_insert` automatically clears `is_delete` when a delete clause is present (per `mod.rs:173–176`), then `.as_delete()` forces it back. This pattern is fragile. Consider adding a dedicated `.as_update()` builder that sets both clauses without touching `is_delete`.
- All PG queries use parameterized binds and correct `sqlx::Row::get` usage — no injection risk there.
- Error handling throughout uses `CdcError` with `?` propagation — no `unwrap()` on fallible paths.
- `tracing::warn!` used correctly for unknown enum variants in delete transforms.
