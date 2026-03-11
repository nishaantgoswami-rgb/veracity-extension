## Review: Block 4b — TypeDB Read Queries

### Status: NEEDS_CHANGES

---

### Critical Issues (must fix)

- [ ] **4.8 — Invalid TypeQL syntax + wrong method** (`typedb_queries.rs:464–501`)

  The spec acceptance criterion explicitly requires `function_call()`. The implementation uses `fetch_query()` with a fabricated `let $result in detect_single_point_of_origin("...");` pattern that is **not valid TypeDB 3.x TypeQL**. TypeDB 3.x has no `let $x in function()` syntax inside a match clause. This will fail at runtime.

  Additionally, `user_id` is directly interpolated into the query string via `format!()` on top of the `QueryBuilder::for_user_result()` call. While UUID validation prevents injection, this double-injection is architecturally wrong and bypasses the security abstraction.

  Fix: use `QueryBuilder::for_user_result(user_id)?.function_call("detect_single_point_of_origin", &[user_id])`. The function signature is `fun detect_single_point_of_origin($uid: string) -> { claim, source-document }` — it takes a string `$uid`, so `function_call()` with a string arg is correct.

- [ ] **4.11 — Wrong row access keys in `match_query` result** (`typedb_queries.rs:627–639`)

  The query is a `match_query` with variables `$docid` (bound via `has document-id $docid`) and `$pub` (bound via `has publisher $pub`). The `concept_row_to_json()` function in `crates/typedb/src/types.rs:97–110` keys rows by **variable name** (from `get_column_names()`), not by attribute name.

  - `row.get_string("document-id")` → should be `row.get_string("docid")`
  - `row.get_string("publisher")` → should be `row.get_string("pub")`

  Both calls will silently return `None` on every row, so `source_document_id` and `publisher` will always be `None` regardless of the actual data.

---

### Warnings (should fix)

- [ ] **4.9 — Spec acceptance criterion not met** (`typedb_queries.rs:504–554`)

  The spec requires `function_call()` for 4.9. The implementation uses an inline match query instead, with a detailed doc comment explaining why (`negation_impacted_theories` takes an entity-typed parameter, not a string, so `function_call()` cannot be used with `&[&str]` args). The reasoning is technically sound and the inline logic correctly replicates the function's body from `veracity-functions.tql:322–335`.

  However, this is an explicit spec violation that should be tracked. Create a follow-up issue to either: (a) add an overloaded `function_call_entity()` API that generates the proper TypeQL for entity-parameter functions, or (b) update the spec to document this pattern.

- [ ] **4.10 — One-directional theory-relationship query** (`typedb_queries.rs:568–596`)

  The query only matches relationships where the target theory is in the `primary-theory` role:
  ```
  $rel (primary-theory: $t1, secondary-theory: $t2) isa theory-relationship
  ```
  If the theory is in the `secondary-theory` role (which happens for symmetric relationship types like `mutually_exclusive`), those relationships are invisible. The functions file has the same bug pattern and documents the fix with an `or` branch. Add a symmetric `or` branch for completeness.

- [ ] **4.3 + 4.5 — Evidence entity not user-scoped** (`typedb_queries.rs:199–225`, `typedb_queries.rs:281–309`)

  In both functions, the `$ev` evidence entity is not constrained with `has user-id $uid`. The spec's primary security rule says "every main entity" must be constrained. While `$ev` is implicitly scoped via user-scoped relations (`workspace-evidence-ref` and `theory-evidence-link`), explicit scoping is defense-in-depth. Spec table for 4.3 and 4.5 does not list `$ev` as requiring explicit scoping — so this is a judgment call, but erring on the side of explicit user-id checks on all entities is safer.

---

### Notes (optional improvements)

- Several result struct fields are `Option<String>` where the spec defines `String` (e.g., `EntityResult.entity_type`, `RelationshipResult.relationship_type`, `TheoryItem.theory_status`). These are pragmatic deviations given nullable schema attributes and are acceptable.

- `EntityResult.last_seen` is always `None` and `first_seen` maps to `created-at`. The schema has no `first-seen` or `last-seen` attributes. These struct fields should either be removed or the schema should be checked against the spec's attribute list (`entity-type`, `first-seen`, `last-seen` are listed in the spec's schema table but absent from the actual `veracity-schema.tql`). The schema is the source of truth.

- `CorroborationResult` (4.11) returns only the first source document plus a total count. The spec design doc template suggests fetching all `$src: document-id, publisher` rows. Consider returning `Vec<(document_id, publisher)>` plus count, or just the count, since the current struct conflates one sample with the aggregate.

- 4.7 citation graph logic branches on `depth >= 2` only. Depths 0 and 1 both hit the `else` branch, and depth 0 would return all documents citing `$doc` (which isn't what depth 0 means). The depth parameter should probably gate at `depth == 0` returning just the root node.

- `mod.rs`: `QueryRouter::new()` still has `todo!()`. This is pre-existing from block 4a and not in scope for block 4b per the spec, but should be tracked for block 4c.
