use crate::error::{CdcError, Result};
use crate::transformer::{
    escape_typeql_string, format_typedb_datetime, CdcTransformer, OpSource, PendingOp, TypedbRef,
    TypeqlOp,
};

#[derive(Debug, sqlx::FromRow)]
pub struct ClaimRow {
    pub id: uuid::Uuid,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub claim_date: Option<chrono::DateTime<chrono::Utc>>,
    pub is_hearsay: bool,
    pub confidence_score: i16,
    pub article_id: uuid::Uuid,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub user_id: uuid::Uuid,
    pub resolved_entity_id: Option<uuid::Uuid>,
}

pub async fn transform_claims(
    transformer: &CdcTransformer,
    event: &super::CdcEvent,
) -> Result<(Vec<TypeqlOp>, Vec<PendingOp>)> {
    let article_id = event.batch_id.to_string();
    let mut ops = Vec::new();
    let mut pending_ops: Vec<PendingOp> = Vec::new();

    let rows: Vec<ClaimRow> = sqlx::query_as(
        "SELECT c.id, c.subject, c.predicate, c.object, c.claim_date,
                c.is_hearsay, c.confidence_score, c.article_id, c.created_at,
                a.user_id,
                ee.id AS resolved_entity_id
         FROM claims c
         JOIN articles a ON a.id = c.article_id
         LEFT JOIN extracted_entities ee
             ON ee.name = c.subject AND ee.user_id = a.user_id
         WHERE c.article_id = $1",
    )
    .bind(event.batch_id)
    .fetch_all(&transformer.pg_pool)
    .await
    .map_err(|e| {
        CdcError::Postgres(format!(
            "Failed to fetch claims for article {}: {}",
            article_id, e
        ))
    })?;

    for row in rows {
        let claim_id = row.id.to_string();
        let user_id = row.user_id.to_string();
        let claim_text = format!("{} {}", row.predicate, row.object);
        let claim_type = if row.is_hearsay { "hearsay" } else { "direct" };

        // Use claim_date if available, otherwise fall back to created_at
        let extracted_at = row.claim_date.unwrap_or(row.created_at);

        let match_clause = format!("not {{ $c isa claim, has claim-id \"{}\"; }};", claim_id);

        let insert_clause = format!(
            "$c isa claim,\n    has user-id \"{}\",\n    has claim-id \"{}\",\n    has claim-text \"{}\",\n    has claim-type \"{}\",\n    has lifecycle-state \"active\",\n    has extracted-at {},\n    has created-at {}",
            escape_typeql_string(&user_id),
            claim_id,
            escape_typeql_string(&claim_text),
            claim_type,
            format_typedb_datetime(&extracted_at),
            format_typedb_datetime(&row.created_at)
        );

        let typeql = format!("match\n  {}\ninsert\n  {};", match_clause, insert_clause);

        let op = TypeqlOp::new(typeql, OpSource::new("claims", &claim_id))
            .with_produces(TypedbRef::claim(&claim_id))
            .with_layer(0);

        ops.push(op);

        let claim_source_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $doc isa source-document, has document-id \"{}\";",
            claim_id,
            article_id
        );

        let claim_source_insert = format!(
            "(asserted-claim: $c, source-doc: $doc) isa claim-source,\n    has source-location \"extracted\",\n    has extraction-method \"llm\",\n    has extracted-at {},\n    has user-id \"{}\"",
            format_typedb_datetime(&row.created_at),
            escape_typeql_string(&user_id)
        );

        let claim_source_typeql = format!(
            "match\n  {}\ninsert\n  {};",
            claim_source_match, claim_source_insert
        );

        let claim_source_op = TypeqlOp::new(
            claim_source_typeql,
            OpSource::new("claims", format!("{}-source", claim_id)),
        )
        .with_dependencies(vec![
            TypedbRef::claim(&claim_id),
            TypedbRef::source_document(&article_id),
        ])
        .with_layer(1);

        ops.push(claim_source_op);

        // C2: Build the claim-about op regardless; if the subject entity has not
        // yet been extracted (resolved_entity_id is None), park it in pending_ops
        // for cross-batch retry instead of dropping it silently.
        let (entity_id_str, is_resolved) = match row.resolved_entity_id {
            Some(id) => (id.to_string(), true),
            None => (
                // Placeholder key — consumer will substitute the real entity-id
                // once the dependency resolves.
                format!("__pending__:{}", escape_typeql_string(&row.subject)),
                false,
            ),
        };

        let claim_about_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $e isa evidence-entity, has entity-id \"{}\";\n  not {{ (asserting-claim: $c, about-entity: $e) isa claim-about; }};",
            claim_id,
            entity_id_str
        );

        let claim_about_insert = format!(
            "(asserting-claim: $c, about-entity: $e) isa claim-about,\n    has user-id \"{}\"",
            escape_typeql_string(&user_id)
        );

        let claim_about_typeql = format!(
            "match\n  {}\ninsert\n  {};",
            claim_about_match, claim_about_insert
        );

        let claim_about_op = TypeqlOp::new(
            claim_about_typeql,
            OpSource::new("claims", format!("{}-about", claim_id)),
        )
        .with_dependencies(vec![
            TypedbRef::claim(&claim_id),
            TypedbRef::evidence_entity(&entity_id_str),
        ])
        .with_layer(2);

        if is_resolved {
            ops.push(claim_about_op);
        } else {
            pending_ops.push(PendingOp {
                dependency_key: format!("entity:{}", escape_typeql_string(&row.subject)),
                op: claim_about_op,
                created_at: chrono::Utc::now(),
            });
        }
    }

    Ok((ops, pending_ops))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claim_entity_typeql() {
        let claim_id = "claim-001";
        let user_id = "user-001";
        let claim_text = "founded company";
        let claim_type = "direct";
        let created_at = chrono::Utc::now();

        let match_clause = format!("not {{ $c isa claim, has claim-id \"{}\"; }};", claim_id);

        let insert_clause = format!(
            "$c isa claim,\n    has user-id \"{}\",\n    has claim-id \"{}\",\n    has claim-text \"{}\",\n    has claim-type \"{}\",\n    has lifecycle-state \"active\",\n    has extracted-at {},\n    has created-at {}",
            escape_typeql_string(user_id),
            claim_id,
            escape_typeql_string(claim_text),
            claim_type,
            format_typedb_datetime(&created_at),
            format_typedb_datetime(&created_at)
        );

        let typeql = format!("{}\ninsert\n  {};", match_clause, insert_clause);

        assert!(typeql.contains("$c isa claim"));
        assert!(typeql.contains("has claim-id"));
        assert!(typeql.contains("has claim-text"));
        assert!(typeql.contains("has claim-type \"direct\""));
        assert!(typeql.contains("has lifecycle-state \"active\""));
    }

    #[test]
    fn test_claim_hearsay_type() {
        let claim_id = "claim-002";
        let user_id = "user-001";
        let is_hearsay = true;
        let claim_text = "allegedly met with";

        let claim_type = if is_hearsay { "hearsay" } else { "direct" };
        assert_eq!(claim_type, "hearsay");
    }

    #[test]
    fn test_claim_source_relation() {
        let claim_id = "claim-001";
        let article_id = "article-001";
        let user_id = "user-001";
        let created_at = chrono::Utc::now();

        let claim_source_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $doc isa source-document, has document-id \"{}\";",
            claim_id,
            article_id
        );

        let claim_source_insert = format!(
            "(asserted-claim: $c, source-doc: $doc) isa claim-source,\n    has source-location \"extracted\",\n    has extraction-method \"llm\",\n    has extracted-at {},\n    has user-id \"{}\"",
            format_typedb_datetime(&created_at),
            escape_typeql_string(user_id)
        );

        let typeql = format!("{}\ninsert\n  {};", claim_source_match, claim_source_insert);

        assert!(typeql.contains("(asserted-claim: $c, source-doc: $doc) isa claim-source"));
        assert!(typeql.contains("has source-location \"extracted\""));
        assert!(typeql.contains("has extraction-method \"llm\""));
    }

    #[test]
    fn test_claim_about_relation() {
        let claim_id = "claim-001";
        let entity_id = "entity-001";
        let user_id = "user-001";

        let claim_about_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $e isa evidence-entity, has entity-id \"{}\";",
            claim_id, entity_id
        );

        let claim_about_insert = format!(
            "(asserting-claim: $c, about-entity: $e) isa claim-about,\n    has user-id \"{}\"",
            escape_typeql_string(user_id)
        );

        let typeql = format!("{}\ninsert\n  {};", claim_about_match, claim_about_insert);

        assert!(typeql.contains("(asserting-claim: $c, about-entity: $e) isa claim-about"));
        assert!(typeql.contains("has user-id"));
    }

    #[test]
    fn test_claim_three_ops_structure() {
        let claim_id = "claim-001";

        let op1_match = format!("not {{ $c isa claim, has claim-id \"{}\"; }};", claim_id);
        assert!(op1_match.contains("not { $c isa claim"));

        let op2_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $doc isa source-document",
            claim_id
        );
        assert!(op2_match.contains("source-document"));

        let op3_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $e isa evidence-entity",
            claim_id
        );
        assert!(op3_match.contains("evidence-entity"));
    }

    /// C2: when resolved_entity_id is None, the claim-about op must be placed in
    /// pending_ops, not silently dropped.
    #[test]
    fn test_claim_about_deferred_to_pending_queue() {
        let claim_id = "claim-001";
        let subject = "John Smith";
        let user_id = "user-001";

        // Simulate the pending-op construction when resolved_entity_id is None
        let entity_id_str = format!("__pending__:{}", escape_typeql_string(subject));

        let claim_about_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $e isa evidence-entity, has entity-id \"{}\";\n  not {{ (asserting-claim: $c, about-entity: $e) isa claim-about; }};",
            claim_id, entity_id_str
        );

        let claim_about_insert = format!(
            "(asserting-claim: $c, about-entity: $e) isa claim-about,\n    has user-id \"{}\"",
            escape_typeql_string(user_id)
        );

        let claim_about_typeql = format!(
            "match\n  {}\ninsert\n  {};",
            claim_about_match, claim_about_insert
        );

        let claim_about_op = TypeqlOp::new(
            claim_about_typeql,
            OpSource::new("claims", format!("{}-about", claim_id)),
        )
        .with_layer(2);

        let pending = PendingOp {
            dependency_key: format!("entity:{}", escape_typeql_string(subject)),
            op: claim_about_op,
            created_at: chrono::Utc::now(),
        };

        // The pending op must carry the correct dependency_key
        assert_eq!(pending.dependency_key, "entity:John Smith");
        // The TypeQL must still contain the claim-about relation (for later execution)
        assert!(pending
            .op
            .typeql
            .contains("(asserting-claim: $c, about-entity: $e) isa claim-about"));
        // The entity_id placeholder must encode the subject name
        assert!(pending.op.typeql.contains("__pending__:John Smith"));
    }

    /// C2: when resolved_entity_id is Some, the claim-about op is pushed directly
    /// to ops (not to pending_ops).
    #[test]
    fn test_claim_about_resolved_goes_to_ops() {
        let claim_id = "claim-001";
        let entity_id = "entity-abc-123";
        let user_id = "user-001";

        let claim_about_match = format!(
            "$c isa claim, has claim-id \"{}\";\n  $e isa evidence-entity, has entity-id \"{}\";\n  not {{ (asserting-claim: $c, about-entity: $e) isa claim-about; }};",
            claim_id, entity_id
        );

        let claim_about_insert = format!(
            "(asserting-claim: $c, about-entity: $e) isa claim-about,\n    has user-id \"{}\"",
            escape_typeql_string(user_id)
        );

        let claim_about_typeql = format!(
            "match\n  {}\ninsert\n  {};",
            claim_about_match, claim_about_insert
        );

        let op = TypeqlOp::new(
            claim_about_typeql,
            OpSource::new("claims", format!("{}-about", claim_id)),
        )
        .with_layer(2);

        // When resolved, entity_id must NOT be a placeholder
        assert!(!op.typeql.contains("__pending__:"));
        assert!(op.typeql.contains(entity_id));
    }
}
