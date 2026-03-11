## Review: Block 3c Transformer Core (Veracity-mol-nybr.3)

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **`deletes::transform_delete` panics instead of returning an error** — `crates/cdc-worker/src/transformer/mod.rs:509`

  Every other stub in this file (`articles`, `entities`, `claims`, `entity_links`, `workspaces`, `lifecycle`) returns `Err(CdcError::Transformation { ... })` when not yet implemented. The `deletes` stub is the only one using `todo!()`, which panics at runtime. In an async Tokio worker, this terminates the current task rather than routing to the DLQ. This is inconsistent with the error-handling contract established by all other stubs.

  Fix: replace `todo!("deletes::transform_delete - Block 3e")` with the same `Err(CdcError::Transformation { ... })` pattern used in the six modules immediately above it.

- [ ] **`with_delete` / `with_insert` builder produces incorrect `is_delete` state for update operations** — `crates/cdc-worker/src/transformer/mod.rs:143-158`

  The `with_delete` builder sets `self.is_delete = true` when `insert_clause.is_none()`. If a caller then chains `.with_insert(...)` to create a match-delete-insert update operation, `is_delete` remains `true` because `with_insert` never clears it. The topo sort splits ops exclusively on `is_delete` — so an update op (`is_delete = true`, `insert_clause = Some(...)`) would be placed in the descending-layer delete batch, executing after all inserts. This is semantically wrong: update ops must interleave with inserts based on their dependency relationships.

  Fix: in `with_insert`, if `delete_clause.is_some()`, clear `is_delete`. The flag should only be `true` when there is a delete clause and no insert clause.

---

### Warnings (should fix)

- [ ] **`topo_sort` uses fixpoint propagation with no cycle detection** — `crates/cdc-worker/src/transformer/topo_sort.rs:62-81` (and 102-121)

  The spec mandates Kahn's algorithm. The fixpoint iteration is functionally equivalent for DAGs but has no cycle detection: a dependency cycle in malformed CDC events causes an infinite loop that hangs the worker. Kahn's algorithm detects cycles naturally because the queue empties before all ops are processed.

  At minimum, add an iteration bound: if `iteration_count > ops.len()`, return `Err(cycle detected)`.

- [ ] **`CdcTransformer.pg_pool` field is unused and will generate a compiler warning** — `crates/cdc-worker/src/transformer/mod.rs:347`

  The field is declared and stored but never accessed. Add `#[allow(dead_code)]` with a comment pointing to Block 3d, or prefix `_pg_pool`.

- [ ] **`test_topo_sort_delete_reverses_order` does not verify positional order** — `crates/cdc-worker/src/transformer/topo_sort.rs:217-250`

  The spec acceptance criterion is "DELETE ops are sorted in reverse layer order (relations before entities)". The test only checks layer values (`claim_source_layer > entity_layer`), not that higher-layer ops appear at earlier indices in the output Vec. Add position assertions (e.g., `assert_eq!(ops[0].source.row_id, "claim-source")`).

---

### Notes (optional improvements)

- `topo_sort_insert` and `topo_sort_delete` are structurally identical except for the final `sort_by` direction. A shared `topo_sort_impl(ops: &mut Vec<TypeqlOp>, reverse: bool)` helper would eliminate duplication — bugs in layer assignment must currently be fixed in two places.

- The `TypedbRefKind` key in `op_produces` uses `format!("{}:{}", kind, id)`. A comment noting the key-uniqueness assumption (non-colliding `Display` + UUID IDs) would clarify the topo sort's correctness dependency.

- `format_typedb_datetime` silently truncates sub-second precision. A doc comment noting this behavior would prevent surprises for callers passing high-precision timestamps.

- `escape_typeql_string` allocates `s.len() * 2` capacity speculatively. For the common case (no special characters), `String::with_capacity(s.len())` with growth as needed is preferable.
