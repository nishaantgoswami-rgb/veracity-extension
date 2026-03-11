# Block 4c: TypeDB Write Operations

## Overview

Implement all Research Graph write operations in `typedb_write.rs`. Each function acquires a write transaction, constructs TypeQL insert/delete via `QueryBuilder`, commits on success, and rolls back on error. No caching or HTTP handlers — just the TypeDB write layer.

## References

- Parent spec: `specs/kg-implementation/block-4-query-router.md` (Section 7)
- Design doc: `docs/design/query-router.md` — Section 9 (write TypeQL templates)
- TypeDB schema: `schemas/typedb/veracity-schema.tql`
- Block 1 API: `crates/typedb/src/query.rs` — `QueryBuilder`, `ScopedQuery`
- Block 4a output: `crates/api/src/query_router/types.rs`, `error.rs`

## Files to Create

```
crates/api/src/query_router/
    typedb_write.rs  — 10 write functions
```

## Files to Modify

```
crates/api/src/query_router/mod.rs  — add `pub mod typedb_write;`
```

## Prerequisites

- Block 4a must be complete (types.rs, error.rs exist)
- Block 1 must be complete (`veracity-typedb` crate)

---

## QueryBuilder API Reference

Available methods on `QueryBuilder::for_user(user_id)`:

| Method | Signature | TypeQL Kind |
|---|---|---|
| `match_query` | `fn match_query(&self, pattern: &str) -> ScopedQuery` | MATCH |
| `fetch_query` | `fn fetch_query(&self, match_pattern: &str, fetch_clause: &str) -> ScopedQuery` | MATCH + FETCH |
| `insert_query` | `fn insert_query(&self, pattern: &str) -> ScopedQuery` | MATCH + INSERT |
| `delete_query` | `fn delete_query(&self, match_pattern: &str, delete_pattern: &str) -> ScopedQuery` | MATCH + DELETE |
| `function_call` | `fn function_call(&self, function_name: &str, args: &[&str]) -> ScopedQuery` | Function invocation |

**There is NO `update_query()` method.** To update attributes, use a DELETE + INSERT sequence within one write transaction (see below).

### How `insert_query` Works

`insert_query(pattern)` wraps the pattern in `match $uid == "<user_id>"; insert <pattern>`. The caller must include `has user-id $uid` on entities being inserted so the user-id binding propagates.

### How `delete_query` Works

`delete_query(match_pattern, delete_pattern)` produces:
```
match <match_pattern with $uid injected>
delete <delete_pattern>;
```

---

## CRITICAL: User-ID Scoping

Same rule as block-4b: every function receives `user_id: &str` and MUST constrain all matched entities to that user via `has user-id $uid` in every match pattern. `QueryBuilder::for_user(user_id)` handles the `$uid` binding.

---

## CRITICAL: Delete Operations with Optional Relations

TypeQL `match ... delete;` silently succeeds with zero matches (it is a no-op, not an error). If you match a theory AND its relations in a single query, and the theory has no relations, the entire delete silently does nothing — the theory remains.

**Use separate queries in sequence within one transaction:**

```rust
// Step 1: Delete evidence links (no-op if none exist)
let q1 = QueryBuilder::for_user(user_id).delete_query(
    &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid;
$link isa theory-evidence-link (theory: $t);", theory_id),
    "$link;",
);
tx.execute(&q1).await?;

// Step 2: Delete question links (no-op if none exist)
let q2 = QueryBuilder::for_user(user_id).delete_query(
    &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid;
$q isa theory-addresses-question (addressing-theory: $t);", theory_id),
    "$q;",
);
tx.execute(&q2).await?;

// Step 3: Delete the theory itself (guaranteed to match if it exists)
let q3 = QueryBuilder::for_user(user_id).delete_query(
    &format!("$t isa working-theory, has theory-id \"{}\", has user-id $uid;", theory_id),
    "$t;",
);
tx.execute(&q3).await?;
tx.commit().await?;
```

---

## CRITICAL: Update Pattern (No `update_query`)

To update an attribute (e.g., `theory-text`), execute DELETE then INSERT in the same write transaction:

```rust
// Delete old attribute
let del = QueryBuilder::for_user(user_id).delete_query(
    &format!(
        "$t isa working-theory, has theory-id \"{}\", has user-id $uid, has theory-text $old;",
        id
    ),
    "$t has $old;",
);
tx.execute(&del).await?;

// Insert new attribute
let ins = QueryBuilder::for_user(user_id).insert_query(
    &format!(
        "$t isa working-theory, has theory-id \"{}\", has user-id $uid; insert $t has theory-text \"{}\";",
        id, escaped_text
    ),
);
tx.execute(&ins).await?;
```

---

## Implementation Details

### Function Pattern

Every function follows this structure:

```rust
pub async fn create_research_question(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
    question_text: &str,
    parent_question_id: Option<&str>,
) -> Result<(), QueryRouterError> {
    let tx = typedb.write_transaction().await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let question_id = uuid::Uuid::new_v4().to_string();
    let query = QueryBuilder::for_user(user_id).insert_query(
        &format!(
            "$q isa research-question, has question-id \"{}\", has question-text \"{}\", has user-id $uid;",
            question_id,
            question_text.replace('"', "\\\""),
        ),
    );
    tx.execute(&query).await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    // Link to workspace
    // Link to parent question if provided
    // ...

    tx.commit().await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;
    Ok(())
}
```

### All 10 Write Functions

| # | Function | HTTP Verb + Path | Notes |
|---|---|---|---|
| 9.1 | `create_research_question(typedb, workspace_id, user_id, question_text, parent_question_id)` | POST .../questions | Insert question entity + link to workspace. Optional parent link. |
| 9.2a | `create_working_theory(typedb, workspace_id, user_id, theory_text)` | POST .../theories | Insert theory entity + link to workspace. |
| 9.2b | `update_working_theory(typedb, theory_id, user_id, theory_text, status)` | PATCH .../theories/{id} | DELETE old attrs + INSERT new (no `update_query`). |
| 9.3 | `link_theory_to_evidence(typedb, theory_id, evidence_id, user_id, qualification)` | POST .../theories/{id}/evidence | Insert `theory-evidence-link` relation. |
| 9.4 | `link_theory_to_question(typedb, theory_id, question_id, user_id)` | POST .../theories/{id}/questions/{qid} | Insert `theory-addresses-question` relation. |
| 9.5 | `create_theory_relationship(typedb, theory_id, related_theory_id, user_id, relationship_type)` | POST .../theories/{id}/relationships | Insert `theory-relationship` relation. |
| 9.6 | `add_reasoning_step(typedb, theory_id, user_id, step_text, chain_position)` | POST .../theories/{id}/reasoning | Insert `reasoning-step` entity + link to theory. |
| 9.7 | `create_annotation(typedb, workspace_id, user_id, target_id, target_type, annotation_text)` | POST .../annotations | Insert `user-annotation` entity. |
| 9.8 | `record_llm_interaction(typedb, interaction_id, workspace_id, user_id, produced_theory_ids, produced_question_ids)` | POST .../llm-interactions | Insert `llm-provenance` + link ALL produced artifacts in ONE transaction. |
| 9.del | `delete_working_theory(typedb, theory_id, user_id)` | DELETE .../theories/{id} | Three separate delete queries in sequence (see CRITICAL note above). |

### Key Implementation Notes

1. **All functions return `Result<(), QueryRouterError>`**. Map TypeDB errors to `QueryRouterError::TypeDB(e.to_string())`.

2. **Cache invalidation is NOT done here.** The route handlers (block-4e) call cache invalidation after a successful write.

3. **`record_llm_interaction`** must insert all produced artifacts in a single write transaction. Loop over `produced_theory_ids` and `produced_question_ids`, inserting provenance links for each.

4. **`delete_working_theory`** must use 3 separate delete queries within one transaction (evidence links, question links, then theory entity). See the CRITICAL note above.

5. **`update_working_theory`** must use DELETE + INSERT for each changed attribute. If both `theory_text` and `status` are provided, delete and re-insert each within the same transaction.

6. **String escaping**: Escape double quotes in user-provided text (`theory_text`, `question_text`, `annotation_text`, `step_text`) with `text.replace('"', "\\\"")` before embedding in TypeQL.

### TypeDB Schema Types Used

**Entities to insert:**
- `research-question` — `question-id`, `question-text`, `user-id`
- `working-theory` — `theory-id`, `theory-text`, `theory-status`, `confidence-score`, `user-id`
- `reasoning-step` — `step-id`, `step-text`, `chain-position`, `user-id`
- `user-annotation` — `annotation-id`, `annotation-text`, `target-id`, `target-type`, `user-id`

**Relations to insert:**
- `theory-evidence-link` (theory: working-theory, evidence: evidence-entity) — `qualification`, `user-id`
- `theory-addresses-question` (addressing-theory: working-theory, addressed-question: research-question) — `user-id`
- `theory-relationship` (theory-a: working-theory, theory-b: working-theory) — `relationship-type`, `user-id`
- `llm-provenance` — `interaction-id`, `user-id`

---

## Acceptance Criteria

- [ ] All 10 functions compile and use `QueryBuilder::for_user(user_id)`
- [ ] `delete_working_theory` uses 3 separate queries in one transaction (not a single combined match)
- [ ] `update_working_theory` uses DELETE + INSERT (no `update_query` call)
- [ ] `record_llm_interaction` inserts all artifacts in a single transaction
- [ ] Every match pattern includes `has user-id $uid` on all user-owned entities
- [ ] User-provided text is escaped before embedding in TypeQL strings
- [ ] No cache invalidation in this layer (deferred to handlers)
- [ ] All functions return `Result<(), QueryRouterError>`
- [ ] No `unwrap()` or `expect()` in production paths
- [ ] Doc comments on all public functions
- [ ] `cargo check -p veracity-api` passes
