#![allow(dead_code)]
#![allow(clippy::ptr_arg)]
#![allow(clippy::unnecessary_lazy_evaluations)]
#![allow(clippy::wrong_self_convention)]
#![allow(clippy::double_ended_iterator_last)]
#![allow(clippy::needless_borrow)]

//! CDC to TypeDB transformer core types and utilities.
//!
//! This module provides the core data structures for transforming CDC events
//! into TypeQL operations, including the topological sort algorithm for
//! dependency ordering.

mod topo_sort;

pub use topo_sort::topo_sort;

use serde::Deserialize;

use crate::error::{CdcError, Result};

/// A reference to a TypeDB entity or relation by its key attribute.
#[derive(Debug, Clone)]
pub struct TypedbRef {
    pub kind: TypedbRefKind,
    pub id: String,
}

impl TypedbRef {
    pub fn new(kind: TypedbRefKind, id: String) -> Self {
        Self { kind, id }
    }

    pub fn source_document(id: impl Into<String>) -> Self {
        Self {
            kind: TypedbRefKind::SourceDocument,
            id: id.into(),
        }
    }

    pub fn evidence_entity(id: impl Into<String>) -> Self {
        Self {
            kind: TypedbRefKind::EvidenceEntity,
            id: id.into(),
        }
    }

    pub fn claim(id: impl Into<String>) -> Self {
        Self {
            kind: TypedbRefKind::Claim,
            id: id.into(),
        }
    }

    pub fn entity_link(id: impl Into<String>) -> Self {
        Self {
            kind: TypedbRefKind::EntityLink,
            id: id.into(),
        }
    }

    pub fn workspace(id: impl Into<String>) -> Self {
        Self {
            kind: TypedbRefKind::Workspace,
            id: id.into(),
        }
    }
}

/// The kind of TypeDB reference, indicating which entity/relation type.
#[derive(Debug, Clone, PartialEq)]
pub enum TypedbRefKind {
    SourceDocument,
    EvidenceEntity,
    Claim,
    EntityLink,
    Workspace,
}

impl std::fmt::Display for TypedbRefKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypedbRefKind::SourceDocument => write!(f, "source-document"),
            TypedbRefKind::EvidenceEntity => write!(f, "evidence-entity"),
            TypedbRefKind::Claim => write!(f, "claim"),
            TypedbRefKind::EntityLink => write!(f, "entity-link"),
            TypedbRefKind::Workspace => write!(f, "workspace"),
        }
    }
}

/// Source table and row ID that generated this operation (for DLQ attribution).
#[derive(Debug, Clone)]
pub struct OpSource {
    pub table: String,
    pub row_id: String,
    /// The batch UUID of the originating CDC event.  Populated by the consumer
    /// so that the handler can map each op back to its Redis stream message.
    pub batch_id: String,
    /// The user ID from the originating CDC event for multi-tenancy filtering.
    /// All TypeDB queries MUST include user-id filtering for security.
    pub user_id: String,
}

impl OpSource {
    pub fn new(table: impl Into<String>, row_id: impl Into<String>) -> Self {
        Self {
            table: table.into(),
            row_id: row_id.into(),
            batch_id: String::new(),
            user_id: String::new(),
        }
    }

    /// Attach the batch UUID that owns this op.  Called by the consumer after
    /// the transformer returns ops, so transformers don't need to set it.
    pub fn with_batch_id(mut self, batch_id: impl Into<String>) -> Self {
        self.batch_id = batch_id.into();
        self
    }

    /// Attach the user ID for multi-tenancy filtering.  Called by the consumer
    /// after the transformer returns ops, so transformers don't need to set it.
    pub fn with_user_id(mut self, user_id: impl Into<String>) -> Self {
        self.user_id = user_id.into();
        self
    }
}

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

impl TypeqlOp {
    pub fn new(typeql: impl Into<String>, source: OpSource) -> Self {
        Self {
            typeql: typeql.into(),
            delete_clause: None,
            insert_clause: None,
            depends_on: None,
            produces: None,
            source,
            layer: 0,
            is_delete: false,
        }
    }

    pub fn with_delete(mut self, delete_clause: impl Into<String>) -> Self {
        self.delete_clause = Some(delete_clause.into());
        if self.insert_clause.is_none() {
            self.is_delete = true;
        }
        self
    }

    pub fn as_delete(mut self) -> Self {
        self.is_delete = true;
        self
    }

    pub fn with_insert(mut self, insert_clause: impl Into<String>) -> Self {
        self.insert_clause = Some(insert_clause.into());
        if self.delete_clause.is_some() {
            self.is_delete = false;
        }
        self
    }

    pub fn with_dependency(mut self, depends_on: TypedbRef) -> Self {
        self.depends_on = Some(depends_on);
        self
    }

    pub fn with_produces(mut self, produces: TypedbRef) -> Self {
        self.produces = Some(produces);
        self
    }

    pub fn with_layer(mut self, layer: u32) -> Self {
        self.layer = layer;
        self
    }

    pub fn is_delete_op(&self) -> bool {
        self.is_delete
    }
}

/// The complete CDC event as published to Redis Streams (deserialized by the consumer).
#[derive(Debug, Clone, Deserialize)]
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
#[derive(Debug, Clone)]
pub struct TransformedBatch {
    pub events: Vec<CdcEvent>,
    pub ops: Vec<TypeqlOp>,
    pub stream_ids: Vec<String>,
}

/// Result of processing a single TypeqlOp.
#[derive(Debug, Clone)]
pub enum OpResult {
    Success { produces: Option<TypedbRef> },
    DependencyMissing { wait_for: TypedbRef },
    PermanentFailure { error: CdcError },
}

/// Escape a string for safe interpolation into TypeQL queries.
///
/// User-controlled strings (title, url, author, claim text, entity names)
/// interpolated into TypeQL queries MUST be escaped.
///
/// Escaping order:
/// 1. Backslash (`\` -> `\\`)
/// 2. Double quote (`"` -> `\"`)
/// 3. Newline (`\n` -> `\\n`)
/// 4. Carriage return (`\r` -> `\\r`)
/// 5. Tab (`\t` -> `\\t`)
pub fn escape_typeql_string(s: &str) -> String {
    let mut result = String::with_capacity(s.len() * 2);
    for c in s.chars() {
        match c {
            '\\' => result.push_str("\\\\"),
            '"' => result.push_str("\\\""),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            _ => result.push(c),
        }
    }
    result
}

/// Format a chrono DateTime as TypeDB datetime literal (ISO 8601 UTC, no timezone offset).
/// TypeDB format: 2026-03-11T09:00:00
pub fn format_typedb_datetime(dt: &chrono::DateTime<chrono::Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_backslash() {
        let input = "word\\break";
        let result = escape_typeql_string(input);
        assert_eq!(result, "word\\\\break");
    }

    #[test]
    fn test_escape_quote() {
        let input = "Author \"A\" said";
        let result = escape_typeql_string(input);
        assert_eq!(result, "Author \\\"A\\\" said");
    }

    #[test]
    fn test_escape_newline() {
        let input = "line1\nline2";
        let result = escape_typeql_string(input);
        assert_eq!(result, "line1\\nline2");
    }

    #[test]
    fn test_escape_carriage_return() {
        let input = "line1\rline2";
        let result = escape_typeql_string(input);
        assert_eq!(result, "line1\\rline2");
    }

    #[test]
    fn test_escape_tab() {
        let input = "col1\tcol2";
        let result = escape_typeql_string(input);
        assert_eq!(result, "col1\\tcol2");
    }

    #[test]
    fn test_escape_combined() {
        let input = "He said \"hello\n\"";
        let result = escape_typeql_string(input);
        assert_eq!(result, "He said \\\"hello\\n\\\"");
    }

    #[test]
    fn test_format_typedb_datetime() {
        use chrono::TimeZone;
        let dt = chrono::Utc.with_ymd_and_hms(2026, 3, 11, 9, 0, 0).unwrap();
        let result = format_typedb_datetime(&dt);
        assert_eq!(result, "2026-03-11T09:00:00");
    }

    #[test]
    fn test_typeql_op_builder() {
        let op = TypeqlOp::new(
            "$doc isa source-document, has entity-id \"123\";",
            OpSource::new("articles", "abc123"),
        )
        .with_produces(TypedbRef::source_document("123"))
        .with_layer(0);

        assert_eq!(
            op.typeql,
            "$doc isa source-document, has entity-id \"123\";"
        );
        assert!(op.produces.is_some());
        assert_eq!(op.layer, 0);
    }

    #[test]
    fn test_typeql_op_delete() {
        let op = TypeqlOp::new(
            "$doc isa source-document, has entity-id \"123\";",
            OpSource::new("articles", "abc123"),
        )
        .with_delete("$doc;");

        assert!(op.is_delete);
        assert!(op.delete_clause.is_some());
    }

    #[test]
    fn test_typedb_ref_kinds() {
        let source_doc = TypedbRef::source_document("doc-1");
        assert_eq!(source_doc.kind, TypedbRefKind::SourceDocument);

        let entity = TypedbRef::evidence_entity("ent-1");
        assert_eq!(entity.kind, TypedbRefKind::EvidenceEntity);

        let claim = TypedbRef::claim("claim-1");
        assert_eq!(claim.kind, TypedbRefKind::Claim);

        let link = TypedbRef::entity_link("link-1");
        assert_eq!(link.kind, TypedbRefKind::EntityLink);

        let ws = TypedbRef::workspace("ws-1");
        assert_eq!(ws.kind, TypedbRefKind::Workspace);
    }

    #[test]
    fn test_typedb_ref_kind_display() {
        assert_eq!(TypedbRefKind::SourceDocument.to_string(), "source-document");
        assert_eq!(TypedbRefKind::EvidenceEntity.to_string(), "evidence-entity");
        assert_eq!(TypedbRefKind::Claim.to_string(), "claim");
        assert_eq!(TypedbRefKind::EntityLink.to_string(), "entity-link");
        assert_eq!(TypedbRefKind::Workspace.to_string(), "workspace");
    }
}

/// CDC Transformer that converts CDC events into TypeQL operations.
pub struct CdcTransformer {
    #[allow(dead_code)]
    pg_pool: sqlx::PgPool,
}

impl CdcTransformer {
    pub fn new(pg_pool: sqlx::PgPool) -> Self {
        Self { pg_pool }
    }

    /// Transform a batch of CDC events into topologically sorted TypeqlOps.
    /// Dispatches to per-table transformers based on event_type/source_table.
    pub async fn transform(&self, events: &[CdcEvent]) -> Result<Vec<TypeqlOp>> {
        let mut all_ops = Vec::new();

        for event in events {
            let ops = self.transform_event(event).await?;
            all_ops.extend(ops);
        }

        topo_sort(&mut all_ops);

        Ok(all_ops)
    }

    async fn transform_event(&self, event: &CdcEvent) -> Result<Vec<TypeqlOp>> {
        match event.event_type.as_str() {
            "articles_inserted" => articles::transform_article(self, event).await,
            "extraction_batch_ready" => match event.source_table.as_str() {
                "extracted_entities" => entities::transform_entities(self, event).await,
                "claims" => claims::transform_claims(self, event).await,
                "entity_links" => entity_links::transform_links(self, event).await,
                _ => {
                    tracing::warn!("Unknown extraction source_table: {}", event.source_table);
                    Ok(vec![])
                }
            },
            "workspaces_inserted" => workspaces::transform_workspace(self, event).await,
            "lifecycle_transition" => lifecycle::transform_lifecycle(self, event).await,
            "entity_soft_deleted" | "entity_hard_deleted" => {
                deletes::transform_delete(self, event).await
            }
            _ => {
                tracing::warn!("Unknown event_type: {}", event.event_type);
                Ok(vec![])
            }
        }
    }
}

mod articles {
    use super::*;

    /// Transform article CDC events into TypeQL operations.
    ///
    /// Returns empty vector for now - actual implementation in Block 3d.
    /// Returning empty allows the consumer to skip these event types gracefully
    /// instead of panicking with todo!().
    pub async fn transform_article(
        _transformer: &CdcTransformer,
        _event: &CdcEvent,
    ) -> Result<Vec<TypeqlOp>> {
        tracing::debug!("articles transformer not yet implemented, skipping event type");
        Ok(vec![])
    }
}

mod entities {
    use super::*;

    /// Transform extracted entity CDC events into TypeQL operations.
    ///
    /// Returns empty vector for now - actual implementation in Block 3d.
    /// Returning empty allows the consumer to skip these event types gracefully
    /// instead of panicking with todo!().
    pub async fn transform_entities(
        _transformer: &CdcTransformer,
        _event: &CdcEvent,
    ) -> Result<Vec<TypeqlOp>> {
        tracing::debug!("entities transformer not yet implemented, skipping event type");
        Ok(vec![])
    }
}

mod claims {
    use super::*;

    /// Transform claim CDC events into TypeQL operations.
    ///
    /// Returns empty vector for now - actual implementation in Block 3d.
    /// Returning empty allows the consumer to skip these event types gracefully
    /// instead of panicking with todo!().
    pub async fn transform_claims(
        _transformer: &CdcTransformer,
        _event: &CdcEvent,
    ) -> Result<Vec<TypeqlOp>> {
        tracing::debug!("claims transformer not yet implemented, skipping event type");
        Ok(vec![])
    }
}

mod entity_links {
    use super::*;

    /// Transform entity link CDC events into TypeQL operations.
    ///
    /// Returns empty vector for now - actual implementation in Block 3d.
    /// Returning empty allows the consumer to skip these event types gracefully
    /// instead of panicking with todo!().
    pub async fn transform_links(
        _transformer: &CdcTransformer,
        _event: &CdcEvent,
    ) -> Result<Vec<TypeqlOp>> {
        tracing::debug!("entity_links transformer not yet implemented, skipping event type");
        Ok(vec![])
    }
}

mod workspaces {
    use super::*;

    /// Transform workspace CDC events into TypeQL operations.
    ///
    /// Returns empty vector for now - actual implementation in Block 3d.
    /// Returning empty allows the consumer to skip these event types gracefully
    /// instead of panicking with todo!().
    pub async fn transform_workspace(
        _transformer: &CdcTransformer,
        _event: &CdcEvent,
    ) -> Result<Vec<TypeqlOp>> {
        tracing::debug!("workspace transformer not yet implemented, skipping event type");
        Ok(vec![])
    }
}

mod lifecycle {
    use super::*;

    /// Transform lifecycle transition CDC events into TypeQL operations.
    ///
    /// Returns empty vector for now - actual implementation in Block 3e.
    /// Returning empty allows the consumer to skip these event types gracefully
    /// instead of panicking with todo!().
    pub async fn transform_lifecycle(
        _transformer: &CdcTransformer,
        _event: &CdcEvent,
    ) -> Result<Vec<TypeqlOp>> {
        tracing::debug!("lifecycle transformer not yet implemented, skipping event type");
        Ok(vec![])
    }
}

mod deletes {
    use super::*;

    pub async fn transform_delete(
        _transformer: &CdcTransformer,
        event: &CdcEvent,
    ) -> Result<Vec<TypeqlOp>> {
        Err(CdcError::Transformation {
            table: event.source_table.clone(),
            id: event.batch_id.to_string(),
            reason: "deletes::transform_delete not yet implemented (Block 3e)".to_string(),
        })
    }
}
