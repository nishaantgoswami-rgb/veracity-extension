# Block 4b: TypeDB Read Queries

## Overview

Implement all 11 TypeDB read query functions in `typedb_queries.rs`. Each function acquires a read transaction, builds a user-scoped TypeQL query via `QueryBuilder`, executes it, and returns a typed Rust struct. No caching, no HTTP handlers — just the TypeDB data access layer.

## References

- Parent spec: `specs/kg-implementation/block-4-query-router.md` (Section 6)
- Design doc: `docs/design/query-router.md` — Sections 4.1–4.11 (TypeQL templates — copy verbatim)
- TypeDB schema: `schemas/typedb/veracity-schema.tql` — attribute names MUST match exactly
- Block 1 API: `crates/typedb/src/query.rs` — `QueryBuilder`, `ScopedQuery` (see API reference below)
- Block 4a output: `crates/api/src/query_router/types.rs`, `error.rs`

## Files to Create

```
crates/api/src/query_router/
    typedb_queries.rs  — 11 read query functions + typed result structs
```

## Files to Modify

```
crates/api/src/query_router/mod.rs  — add `pub mod typedb_queries;`
```

## Prerequisites

- Block 4a must be complete (types.rs, error.rs exist)
- Block 1 must be complete (`veracity-typedb` crate with `QueryBuilder`, `TypeDbPool`)

---

## CRITICAL: User-ID Scoping — Security Requirement

Every query function receives `user_id: &str` and MUST constrain ALL matched entities/relations to that user. Omitting `has user-id $uid` from any entity match creates a **cross-user data leak**.

**Mandatory pattern for EVERY query function:**

1. Call `QueryBuilder::for_user(user_id)` — this injects `$uid == "<user_id>";`
2. In the match pattern, add `has user-id $uid` on **every** main entity and user-owned relation

```rust
// WRONG — cross-user data leak
let query = QueryBuilder::for_user(user_id).fetch_query(
    &format!("$e isa evidence-entity, has entity-id \"{}\";", eid),
    "$e: entity-id, name;",
);

// CORRECT — user-scoped
let query = QueryBuilder::for_user(user_id).fetch_query(
    &format!("$e isa evidence-entity, has entity-id \"{}\", has user-id $uid;", eid),
    "$e: entity-id, name;",
);
```

---

## QueryBuilder API Reference

Available methods on `QueryBuilder::for_user(user_id)`:

| Method | Signature | TypeQL Kind | Use Case |
|---|---|---|---|
| `match_query` | `fn match_query(&self, pattern: &str) -> ScopedQuery` | MATCH | Read-only queries |
| `fetch_query` | `fn fetch_query(&self, match_pattern: &str, fetch_clause: &str) -> ScopedQuery` | MATCH + FETCH | Attribute extraction |
| `insert_query` | `fn insert_query(&self, pattern: &str) -> ScopedQuery` | MATCH + INSERT | Create entities/relations |
| `delete_query` | `fn delete_query(&self, match_pattern: &str, delete_pattern: &str) -> ScopedQuery` | MATCH + DELETE | Delete entities/relations |
| `function_call` | `fn function_call(&self, function_name: &str, args: &[&str]) -> ScopedQuery` | Function invocation | Inference functions |

**There is NO `update_query()` method.** (Relevant to block-4c, not this sub-task.)

`QueryBuilder::for_user(user_id)` validates UUID format and panics on invalid input. Use `QueryBuilder::for_user_result(user_id)` if you need a `Result` instead.

`ScopedQuery` has:
- `to_typeql() -> &str` — the final TypeQL string
- `user_id() -> &str` — the user ID

---

## Implementation Details

### Function Signatures and User-ID Scoping

Each function follows this pattern:

```rust
pub async fn fetch_entity(
    typedb: &TypeDbPool,
    entity_id: &str,
    user_id: &str,
) -> Result<EntityResult, QueryRouterError> {
    let tx = typedb.read_transaction().await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = QueryBuilder::for_user(user_id).fetch_query(
        &format!("$e isa evidence-entity, has entity-id \"{}\", has user-id $uid;", entity_id),
        "$e: entity-id, name, entity-type, first-seen, last-seen, lifecycle-state;",
    );

    let row = tx.execute_one(&query).await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    // Deserialize row into EntityResult
    Ok(EntityResult { /* ... */ })
}
```

### All 11 Functions

| # | Function | User-ID Scoping Pattern | QueryBuilder Method |
|---|---|---|---|
| 4.1 | `fetch_entity(typedb, entity_id, user_id)` | `$e ... has user-id $uid;` | `fetch_query` |
| 4.2 | `fetch_direct_relationships(typedb, entity_id, user_id)` | `$e ... has user-id $uid; $link ... has user-id $uid;` | `fetch_query` |
| 4.3 | `fetch_workspace_evidence(typedb, workspace_id, user_id)` | `$w ... has user-id $uid; $ref ... has user-id $uid;` | `fetch_query` |
| 4.4 | `fetch_working_theories(typedb, workspace_id, user_id)` | `$t ... has user-id $uid;` | `fetch_query` |
| 4.5 | `fetch_theory_evidence_links(typedb, theory_id, user_id)` | `$t ... has user-id $uid; $link ... has user-id $uid;` | `fetch_query` |
| 4.6 | `fetch_evidence_lifecycle(typedb, entity_id, user_id)` | `$e ... has user-id $uid;` | `fetch_query` |
| 4.7 | `fetch_citation_graph(typedb, document_id, depth, user_id)` | `$doc ... has user-id $uid; $cited ... has user-id $uid;` | `match_query` or `fetch_query` |
| 4.8 | `run_single_point_of_origin(typedb, user_id)` | Function call — user_id passed as argument | `function_call` |
| 4.9 | `run_cascading_negation(typedb, negated_entity_id, user_id)` | Function call — user_id passed as argument | `function_call` |
| 4.10 | `fetch_theory_relationships(typedb, theory_id, user_id)` | `$t1 ... has user-id $uid; $rel ... has user-id $uid;` | `fetch_query` |
| 4.11 | `fetch_corroboration_count(typedb, link_id, user_id)` | `$link ... has user-id $uid;` | `match_query` |

### TypeDB Schema Entity/Relation Types

These are the TypeDB types referenced in the queries. Attribute names MUST match the schema exactly:

**Entities:**
- `evidence-entity` — attrs: `entity-id`, `name`, `entity-type`, `first-seen`, `last-seen`, `lifecycle-state`, `user-id`
- `working-theory` — attrs: `theory-id`, `theory-text`, `theory-status`, `confidence-score`, `user-id`
- `research-question` — attrs: `question-id`, `question-text`, `user-id`
- `source-document` — attrs: `document-id`, `source-url`, `title`, `user-id`
- `research-workspace` — attrs: `workspace-id`, `user-id`
- `reasoning-step` — attrs: `step-id`, `step-text`, `chain-position`, `user-id`
- `user-annotation` — attrs: `annotation-id`, `annotation-text`, `target-id`, `target-type`, `user-id`

**Relations:**
- `evidence-reference` (workspace: research-workspace, evidence: evidence-entity) — attrs: `user-id`
- `theory-evidence-link` (theory: working-theory, evidence: evidence-entity) — attrs: `qualification`, `user-id`
- `theory-addresses-question` (addressing-theory: working-theory, addressed-question: research-question) — attrs: `user-id`
- `theory-relationship` (theory-a: working-theory, theory-b: working-theory) — attrs: `relationship-type`, `user-id`
- `citation-link` (citing: source-document, cited: source-document) — attrs: `user-id`
- `entity-mention` (document: source-document, mentioned: evidence-entity) — attrs: `user-id`
- `llm-provenance` — attrs: `interaction-id`, `user-id`

### Result Structs

Define one result struct per function. All derive `serde::Serialize` and `Clone`:

```rust
#[derive(Debug, Clone, serde::Serialize)]
pub struct EntityResult {
    pub entity_id: String,
    pub name: String,
    pub entity_type: String,
    pub first_seen: Option<String>,
    pub last_seen: Option<String>,
    pub lifecycle_state: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RelationshipResult {
    pub link_entity_id: String,
    pub link_entity_name: String,
    pub link_entity_type: String,
    pub relationship_type: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EvidenceItem {
    pub entity_id: String,
    pub name: String,
    pub entity_type: String,
    pub lifecycle_state: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TheoryItem {
    pub theory_id: String,
    pub theory_text: String,
    pub theory_status: String,
    pub confidence_score: Option<f64>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct TheoryEvidenceLinkResult {
    pub evidence_entity_id: String,
    pub evidence_name: String,
    pub qualification: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CitationNode {
    pub document_id: String,
    pub title: String,
    pub source_url: String,
    pub cited_documents: Vec<CitationNode>,
}
```

Define additional structs as needed for functions 4.6–4.11.

### Important Notes

- The TypeQL templates in the design doc use `"<entity_id>"` placeholders. In the implementation, inject values via `format!()` into the pattern string passed to `QueryBuilder`. The `QueryBuilder` handles `$uid` injection separately.
- Attribute names in TypeQL must match `schemas/typedb/veracity-schema.tql` exactly (e.g., `entity-id` not `entity_id`, `lifecycle-state` not `lifecycle_state`).
- All functions return `Result<T, QueryRouterError>`. Map TypeDB errors to `QueryRouterError::TypeDB(e.to_string())`.
- Do NOT apply timeouts inside these functions. Timeouts are applied at the call site in `combined.rs` or `dispatch()`.

---

## Acceptance Criteria

- [ ] All 11 functions compile and use `QueryBuilder::for_user(user_id)` for every query
- [ ] Every match pattern includes `has user-id $uid` on all user-owned entities and relations
- [ ] No raw string interpolation of `user_id` — only via `QueryBuilder`
- [ ] TypeQL attribute names match the schema in `schemas/typedb/veracity-schema.tql`
- [ ] All result structs derive `serde::Serialize` and `Clone`
- [ ] Functions 4.8 and 4.9 use `function_call()`, not `match_query()`
- [ ] No `unwrap()` or `expect()` in production paths
- [ ] Doc comments on all public functions and structs
- [ ] `cargo check -p veracity-api` passes
