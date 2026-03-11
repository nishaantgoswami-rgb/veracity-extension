# Block 3c: Transformer Core (mod.rs, topo_sort.rs)

## Overview

Implement the core transformer types (`TypeqlOp`, `TypedbRef`, `CdcEvent`) and the topological sort algorithm that orders operations by dependency layer. This module defines the data structures that ALL per-table transformers (3d) and lifecycle/delete handlers (3e) produce. No per-table transformation logic here — just the shared types, `escape_typeql_string()`, and `topo_sort()`.

## References

- Parent spec: `specs/kg-implementation/block-3-cdc-pipeline.md` (Component 8, "Type Definitions", "Critical Implementation Patterns")
- TypeDB schema: `schemas/typedb/veracity-schema.tql` — for understanding `@key` attributes and entity hierarchy

## Files to Create

```
crates/cdc-worker/src/transformer/
├── mod.rs
└── topo_sort.rs
```

## Implementation Details

### 1. `transformer/mod.rs` — Core Types

> **CRITICAL: TypeqlOp Clause Separation**
>
> The `TypeqlOp` struct stores **match, delete, and insert clauses separately** — NOT as a monolithic TypeQL string. The consumer/handler assembles them into valid TypeQL at execution time. This prevents substring-split bugs (e.g., splitting on the word "delete" when it appears in attribute values).

```rust
/// A single TypeQL operation to be executed against TypeDB.
/// Operations are ordered by the topological sort before execution.
#[derive(Debug, Clone)]
pub struct TypeqlOp {
    /// The match clause (without "match" keyword). Used for all operation types.
    pub typeql: String,
    /// Optional delete clause. If Some, the handler emits: match {typeql}; delete {delete_clause};
    /// If None and insert_clause is None, the handler treats typeql as a complete statement.
    pub delete_clause: Option<String>,
    /// Optional insert clause. If Some (and delete is None): match {typeql}; insert {insert_clause};
    /// If both delete and insert are Some: match-delete-insert (update pattern).
    pub insert_clause: Option<String>,
    /// Dependency kind and ID that must exist in TypeDB before this op can run.
    /// None = no dependency (entity inserts, for example).
    pub depends_on: Option<TypedbRef>,
    /// What this op produces in TypeDB (so dependents can be scheduled after it).
    pub produces: Option<TypedbRef>,
    /// The table and row ID that generated this op (for DLQ attribution).
    pub source: OpSource,
    /// Topological layer. Set by topo_sort; 0 = no deps, higher = depends on lower.
    pub layer: u32,
    /// DELETE operations have reversed dependency order.
    pub is_delete: bool,
}
```

> **CRITICAL: `entity-id` is the `@key`, NOT `document-id`**
>
> The TypeDB schema declares `entity-id` as `@key` on `evidence-entity` (parent of `source-document`). All idempotency guards (`not { ... }`) must match on `entity-id`. `document-id` is a secondary attribute, not the identity key. Getting this wrong causes @key constraint violations.

```rust
/// A reference to a TypeDB entity or relation by its key attribute.
#[derive(Debug, Clone)]
pub struct TypedbRef {
    pub kind: TypedbRefKind,
    pub id: String,  // UUID as string
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypedbRefKind {
    SourceDocument,  // entity-id (NOT document-id)
    EvidenceEntity,  // entity-id
    Claim,           // claim-id
    EntityLink,      // link-id
    Workspace,       // workspace-id
}

#[derive(Debug, Clone)]
pub struct OpSource {
    pub table: String,
    pub row_id: String,
}
```

#### CDC Event Types

```rust
/// The complete CDC event as published to Redis Streams (deserialized by the consumer).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct CdcEvent {
    pub event_type: String,
    pub source_table: String,
    pub batch_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub workspace_id: Option<uuid::Uuid>,
    pub row_count: Option<i32>,
    pub min_created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub max_created_at: Option<chrono::DateTime<chrono::Utc>>,
    pub staging_id: i64,
}

/// A processed batch ready to be committed to TypeDB.
pub struct TransformedBatch {
    pub events: Vec<CdcEvent>,
    pub ops: Vec<TypeqlOp>,   // Topologically sorted
    pub stream_ids: Vec<String>,  // Redis Streams message IDs (for XACK)
}

/// Result of processing a single TypeqlOp.
pub enum OpResult {
    Success { produces: Option<TypedbRef> },
    DependencyMissing { wait_for: TypedbRef },
    PermanentFailure { error: CdcError },
}
```

#### `CdcTransformer` struct

```rust
pub struct CdcTransformer {
    pg_pool: sqlx::PgPool,
}

impl CdcTransformer {
    pub fn new(pg_pool: sqlx::PgPool) -> Self;

    /// Transform a batch of CDC events into topologically sorted TypeqlOps.
    /// Dispatches to per-table transformers based on event_type/source_table.
    pub async fn transform(&self, events: &[CdcEvent]) -> Result<Vec<TypeqlOp>>;
}
```

The `transform()` method dispatches based on `event_type`:
- `"articles_inserted"` -> `articles::transform_article()`
- `"extraction_batch_ready"` + `source_table = "extracted_entities"` -> `entities::transform_entities()`
- `"extraction_batch_ready"` + `source_table = "claims"` -> `claims::transform_claims()`
- `"extraction_batch_ready"` + `source_table = "entity_links"` -> `entity_links::transform_links()`
- `"workspaces_inserted"` -> `workspaces::transform_workspace()`
- `"lifecycle_transition"` -> `lifecycle::transform_lifecycle()`
- `"entity_soft_deleted"` / `"entity_hard_deleted"` -> `deletes::transform_delete()`

Leave the per-table functions as `todo!()` stubs — they are implemented in Block 3d and 3e.

#### `escape_typeql_string()`

> **CRITICAL: TypeQL String Escaping — Security Requirement**
>
> All user-controlled strings (title, url, author, claim text, entity names) interpolated into TypeQL queries MUST be escaped.

```rust
pub fn escape_typeql_string(s: &str) -> String
```

**Required escaping (in this order):**

| Input | Output | Why |
|-------|--------|-----|
| `\` | `\\` | Backslash escape (must be first) |
| `"` | `\"` | Quote escape (strings are double-quoted in TypeQL) |
| newline | `\n` | Control character |
| carriage return | `\r` | Control character |
| tab | `\t` | Control character |

**Unit tests required:**
- Backslash in title: `"word\break"` produces `"word\\break"` in query
- Quotes in author: `Author "A" said` produces `Author \"A\" said` in query
- Newlines in text: `"line1\nline2"` produces `"line1\\nline2"` in query
- Combined: `He said "hello\n"` produces `He said \"hello\\n\"`

#### Datetime formatting helper

```rust
/// Format a chrono DateTime as TypeDB datetime literal (ISO 8601 UTC, no timezone offset).
/// TypeDB format: 2026-03-11T09:00:00
pub fn format_typedb_datetime(dt: &chrono::DateTime<chrono::Utc>) -> String
```

### 2. `transformer/topo_sort.rs` — Topological Sort

Implements Kahn's algorithm to order `Vec<TypeqlOp>` by dependency layer.

**Layer assignments for INSERT operations:**

| Layer | Types | Reason |
|---|---|---|
| 0 | `source-document`, `evidence-entity` subtypes, `workspace`, `claim` | No TypeDB dependencies |
| 1 | `claim-source` | Requires `claim` (layer 0) + `source-document` (layer 0) |
| 1 | `entity-link` (extracted-link) | Requires two `evidence-entity` (layer 0) |
| 2 | `claim-about` | Requires `claim` (layer 0) + `evidence-entity` (layer 0) |
| 2 | `provenance` | Requires `entity-link` (layer 1) + `source-document` (layer 0) |
| 3 | Lifecycle relations (`negation`, `retraction`, etc.) | Requires existing entities (layer 0) |

For DELETE operations, reverse the layer order: relations before entities (layer 2 -> 1 -> 0).

```rust
/// Topologically sort a list of TypeqlOps using Kahn's algorithm.
/// Sets the `layer` field on each op. Returns ops sorted by layer (ascending for inserts,
/// descending for deletes).
pub fn topo_sort(ops: &mut Vec<TypeqlOp>)
```

The algorithm:
1. Build a dependency graph from `depends_on` and `produces` fields
2. Ops with `depends_on = None` go to layer 0
3. Ops whose dependency was produced by a layer-N op go to layer N+1
4. If a dependency cannot be resolved within the batch (produced by an op not in this batch), keep the layer from `depends_on` but mark for potential deferred processing
5. Sort by layer ascending (for inserts) or descending (for deletes based on `is_delete` flag)

## Acceptance Criteria

- [ ] `TypeqlOp` struct stores match, delete, and insert clauses separately (NOT monolithic)
- [ ] `TypedbRefKind::SourceDocument` references `entity-id`, not `document-id`
- [ ] `escape_typeql_string()` correctly escapes backslash, quotes, newline, CR, tab
- [ ] `format_typedb_datetime()` produces ISO 8601 UTC without timezone offset
- [ ] Topological sort places layer-0 ops before layer-1, layer-1 before layer-2
- [ ] DELETE ops are sorted in reverse layer order (relations before entities)
- [ ] `CdcTransformer::transform()` dispatches to correct per-table transformer based on event_type
- [ ] Unit test: `escape_typeql_string` with backslash, quotes, newlines
- [ ] Unit test: topo sort places provenance (layer 2) after entity-link (layer 1) after entities (layer 0)
- [ ] Unit test: topo sort reverses order for delete operations
