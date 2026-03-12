//! Delete propagation transformer.
//!
//! Handles delete events from CDC:
//! - entity_soft_deleted: Update lifecycle-state to "deleted"
//! - entity_hard_deleted: Cascade delete relations then entity
//! - user_account_deleted: GDPR purge all user data

use sqlx::Row;

use crate::error::Result;
use crate::transformer::{escape_typeql_string, OpSource, TypedbRef, TypedbRefKind, TypeqlOp};

/// Delete event types.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DeleteType {
    Soft,
    Hard,
    UserAccount,
}

impl DeleteType {
    pub fn from_event_type(event_type: &str) -> Option<Self> {
        match event_type {
            "entity_soft_deleted" => Some(Self::Soft),
            "entity_hard_deleted" => Some(Self::Hard),
            "user_account_deleted" => Some(Self::UserAccount),
            _ => None,
        }
    }
}

/// Data from cdc_delete_log table.
#[derive(Debug)]
pub struct DeleteEvent {
    pub id: i64,
    pub entity_id: uuid::Uuid,
    pub entity_type: String,
    pub user_id: uuid::Uuid,
    pub hard_delete: bool,
}

/// Query delete events from PostgreSQL.
pub async fn query_pending_deletes(pg_pool: &sqlx::PgPool, limit: i64) -> Result<Vec<DeleteEvent>> {
    let rows = sqlx::query(
        r#"
        SELECT id, entity_id, entity_type, user_id, hard_delete
        FROM cdc_delete_log
        WHERE processed = FALSE
        ORDER BY id ASC
        LIMIT $1
        "#,
    )
    .bind(limit)
    .fetch_all(pg_pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| DeleteEvent {
            id: row.get("id"),
            entity_id: row.get("entity_id"),
            entity_type: row.get("entity_type"),
            user_id: row.get("user_id"),
            hard_delete: row.get("hard_delete"),
        })
        .collect())
}

/// Query a single delete event by ID.
pub async fn query_delete_event(pg_pool: &sqlx::PgPool, event_id: i64) -> Result<DeleteEvent> {
    let row = sqlx::query(
        r#"
        SELECT id, entity_id, entity_type, user_id, hard_delete
        FROM cdc_delete_log
        WHERE id = $1
        "#,
    )
    .bind(event_id)
    .fetch_one(pg_pool)
    .await?;

    Ok(DeleteEvent {
        id: row.get("id"),
        entity_id: row.get("entity_id"),
        entity_type: row.get("entity_type"),
        user_id: row.get("user_id"),
        hard_delete: row.get("hard_delete"),
    })
}

/// Mark delete log rows as processed.
pub async fn mark_deletes_processed(pg_pool: &sqlx::PgPool, ids: &[i64]) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }

    // Use parameterized query with array bind to prevent SQL injection
    sqlx::query(
        r#"UPDATE cdc_delete_log SET processed = TRUE, processed_at = NOW() WHERE id = ANY($1::bigint[])"#,
    )
    .bind(ids)
    .execute(pg_pool)
    .await?;
    Ok(())
}

/// Write a row to user_purge_log after successful GDPR account purge.
/// This should be called only after TypeDB has successfully deleted all
/// relations and entities for the user.
pub async fn write_user_purge_log(
    pg_pool: &sqlx::PgPool,
    user_id: uuid::Uuid,
    initiated_at: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO user_purge_log (user_id, initiated_at, completed_at, verified)
        VALUES ($1, $2, NOW(), TRUE)
        "#,
    )
    .bind(user_id)
    .bind(initiated_at)
    .execute(pg_pool)
    .await?;
    Ok(())
}

/// Generate a TypeQL count query to verify all relations for a user have been deleted.
/// Returns the TypeQL string that can be executed to check remaining relation count.
pub fn generate_relation_verification_query(user_id: &uuid::Uuid) -> String {
    let escaped_user_id = escape_typeql_string(&user_id.to_string());
    format!(
        r#"match $rel isa relation, has user-id "{}"; get $rel; count;"#,
        escaped_user_id
    )
}

/// Generate a TypeQL count query to verify all entities for a user have been deleted.
/// Returns the TypeQL string that can be executed to check remaining entity count.
pub fn generate_entity_verification_query(user_id: &uuid::Uuid) -> String {
    let escaped_user_id = escape_typeql_string(&user_id.to_string());
    format!(
        r#"match $e isa evidence-entity, has user-id "{}"; get $e; count;"#,
        escaped_user_id
    )
}

/// Transform a soft delete event into TypeQL operation.
fn transform_soft_delete(event: &DeleteEvent) -> Vec<TypeqlOp> {
    let source = OpSource::new("cdc_delete_log", event.id.to_string());
    let entity_id_str = event.entity_id.to_string();

    let (type_ref_kind, key_attr) = match event.entity_type.as_str() {
        "extracted_entities" => (TypedbRefKind::EvidenceEntity, "entity-id"),
        "claims" => (TypedbRefKind::Claim, "claim-id"),
        "entity_links" => (TypedbRefKind::EntityLink, "link-id"),
        _ => {
            tracing::warn!("Unknown entity_type in soft delete: {}", event.entity_type);
            return vec![];
        }
    };

    let typeql = format!(
        "$e isa {}, has {} \"{}\", has lifecycle-state $s;",
        type_ref_kind, key_attr, entity_id_str
    );
    let delete_clause = "$e has lifecycle-state $s;";
    let insert_clause = "$e has lifecycle-state \"deleted\";";

    let target_ref = TypedbRef::new(type_ref_kind, entity_id_str.clone());

    // Soft delete is a match-delete-insert update (not a structural deletion).
    // is_delete stays false — only hard deletes set is_delete = true.
    vec![TypeqlOp::new(typeql, source)
        .with_delete(delete_clause)
        .with_insert(insert_clause)
        .with_dependency(target_ref)]
}

/// Transform a hard delete event into TypeQL operations.
/// Returns TWO ops in order: relation delete first, then entity delete.
fn transform_hard_delete(event: &DeleteEvent) -> Vec<TypeqlOp> {
    let source = OpSource::new("cdc_delete_log", event.id.to_string());
    let entity_id_str = event.entity_id.to_string();

    let (entity_type, key_attr) = match event.entity_type.as_str() {
        "extracted_entities" => ("evidence-entity", "entity-id"),
        "claims" => ("claim", "claim-id"),
        "entity_links" => ("entity-link", "link-id"),
        _ => {
            tracing::warn!("Unknown entity_type in hard delete: {}", event.entity_type);
            return vec![];
        }
    };

    let target_ref = TypedbRef::new(
        match event.entity_type.as_str() {
            "extracted_entities" => TypedbRefKind::EvidenceEntity,
            "claims" => TypedbRefKind::Claim,
            "entity_links" => TypedbRefKind::EntityLink,
            _ => TypedbRefKind::EvidenceEntity,
        },
        entity_id_str.clone(),
    );

    let typeql1 = format!(
        "$e isa {}, has {} \"{}\"; $rel ($e) isa relation;",
        entity_type, key_attr, entity_id_str
    );
    // TypeDB 3.x: delete clause uses "$rel;" not "$rel isa relation;"
    let delete_clause1 = "$rel;";

    let typeql2 = format!(
        "$e isa {}, has {} \"{}\";",
        entity_type, key_attr, entity_id_str
    );
    // TypeDB 3.x: delete clause uses "$e;" not "$e isa type;" per the syntax guide
    // The type is already specified in the match clause
    let delete_clause2 = "$e;";

    vec![
        TypeqlOp::new(typeql1, source.clone())
            .with_delete(delete_clause1)
            .with_dependency(target_ref.clone())
            .as_delete(),
        TypeqlOp::new(typeql2, source)
            .with_delete(delete_clause2)
            .with_dependency(target_ref)
            .as_delete(),
    ]
}

/// Transform a GDPR account purge into TypeQL operations.
/// Deletes all relations first, then all entities owned by the user.
fn transform_user_purge(user_id: uuid::Uuid, staging_id: i64) -> Vec<TypeqlOp> {
    let source = OpSource::new("user_purge", staging_id.to_string());
    let user_id_str = user_id.to_string();

    let typeql1 = format!("$rel isa relation, has user-id \"{}\";", user_id_str);
    // TypeDB 3.x: delete clause uses "$rel;" not "$rel isa relation;"
    let delete1 = "$rel;";

    let typeql2 = format!("$e isa evidence-entity, has user-id \"{}\";", user_id_str);
    let delete2 = "$e;";

    vec![
        TypeqlOp::new(typeql1, source.clone())
            .with_delete(delete1)
            .as_delete(),
        TypeqlOp::new(typeql2, source)
            .with_delete(delete2)
            .as_delete(),
    ]
}

/// Transform a delete event into TypeQL operations.
pub fn transform_delete(event: &DeleteEvent) -> Vec<TypeqlOp> {
    if event.hard_delete {
        transform_hard_delete(event)
    } else {
        transform_soft_delete(event)
    }
}

/// Transform a user account deletion (GDPR purge).
pub fn transform_user_delete(user_id: uuid::Uuid, staging_id: i64) -> Vec<TypeqlOp> {
    transform_user_purge(user_id, staging_id)
}

/// Data structure containing all components needed for a GDPR account purge.
/// Includes the TypeQL delete operations, verification queries, and metadata.
pub struct UserPurgePlan {
    /// The user ID being purged.
    pub user_id: uuid::Uuid,
    /// TypeQL operations to delete all relations owned by the user.
    pub delete_relation_ops: Vec<TypeqlOp>,
    /// TypeQL operations to delete all entities owned by the user.
    pub delete_entity_ops: Vec<TypeqlOp>,
    /// Verification query to count remaining relations after delete.
    pub relation_verification_query: String,
    /// Verification query to count remaining entities after delete.
    pub entity_verification_query: String,
    /// The staging ID for this purge operation.
    pub staging_id: i64,
}

/// Generate a complete GDPR account purge plan with verification queries.
/// This function returns all components needed for the purge:
/// 1. Delete relations operation
/// 2. Verify relations deleted (count query)
/// 3. Delete entities operation
/// 4. Verify entities deleted (count query)
/// 5. Write to user_purge_log on success
///
/// The consumer should execute these in order:
/// 1. Execute delete_relation_ops
/// 2. Execute relation_verification_query - if count > 0, retry step 1
/// 3. Execute delete_entity_ops
/// 4. Execute entity_verification_query - if count > 0, retry step 3
/// 5. Call write_user_purge_log to log completion
pub fn create_user_purge_plan(user_id: uuid::Uuid, staging_id: i64) -> UserPurgePlan {
    let source = OpSource::new("user_purge", staging_id.to_string());
    let user_id_str = user_id.to_string();

    // Delete relations operation
    let typeql1 = format!("$rel isa relation, has user-id \"{}\";", user_id_str);
    // TypeDB 3.x: delete clause uses "$rel;" not "$rel isa relation;"
    let delete1 = "$rel;";
    let delete_relation_op = TypeqlOp::new(typeql1, source.clone())
        .with_delete(delete1)
        .as_delete();

    // Delete entities operation
    let typeql2 = format!("$e isa evidence-entity, has user-id \"{}\";", user_id_str);
    let delete2 = "$e;";
    let delete_entity_op = TypeqlOp::new(typeql2, source)
        .with_delete(delete2)
        .as_delete();

    // Verification queries
    let relation_verification_query = generate_relation_verification_query(&user_id);
    let entity_verification_query = generate_entity_verification_query(&user_id);

    UserPurgePlan {
        user_id,
        delete_relation_ops: vec![delete_relation_op],
        delete_entity_ops: vec![delete_entity_op],
        relation_verification_query,
        entity_verification_query,
        staging_id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_delete_type_from_event_type() {
        assert_eq!(
            DeleteType::from_event_type("entity_soft_deleted"),
            Some(DeleteType::Soft)
        );
        assert_eq!(
            DeleteType::from_event_type("entity_hard_deleted"),
            Some(DeleteType::Hard)
        );
        assert_eq!(
            DeleteType::from_event_type("user_account_deleted"),
            Some(DeleteType::UserAccount)
        );
        assert_eq!(DeleteType::from_event_type("unknown"), None);
    }

    #[test]
    fn test_soft_delete_ops_order() {
        let event = DeleteEvent {
            id: 1,
            entity_id: uuid::Uuid::new_v4(),
            entity_type: "extracted_entities".to_string(),
            user_id: uuid::Uuid::new_v4(),
            hard_delete: false,
        };

        let ops = transform_soft_delete(&event);
        assert_eq!(ops.len(), 1);
        // Soft delete is a match-delete-insert lifecycle-state update, not a structural deletion.
        // Only hard deletes set is_delete = true.
        assert!(
            !ops[0].is_delete_op(),
            "soft delete should NOT be a delete op (it's a state update)"
        );
        // Should have both delete and insert clauses for the match-delete-insert pattern
        assert!(ops[0].delete_clause.is_some());
        assert!(ops[0].insert_clause.is_some());
    }

    #[test]
    fn test_hard_delete_relation_first() {
        let event = DeleteEvent {
            id: 1,
            entity_id: uuid::Uuid::new_v4(),
            entity_type: "extracted_entities".to_string(),
            user_id: uuid::Uuid::new_v4(),
            hard_delete: true,
        };

        let ops = transform_hard_delete(&event);
        assert_eq!(ops.len(), 2);

        let op1 = &ops[0];
        let op2 = &ops[1];

        assert!(op1.is_delete_op());
        assert!(op2.is_delete_op());

        assert!(op1.typeql.contains("$rel ($e) isa relation"));
        // TypeDB 3.x: delete clause uses "$rel;" not "$rel isa relation;"
        assert!(op1.delete_clause.as_ref().unwrap().contains("$rel;"));
        assert!(op2.delete_clause.as_ref().unwrap().contains("$e;"));
    }

    #[test]
    fn test_soft_delete_claim() {
        let event = DeleteEvent {
            id: 1,
            entity_id: uuid::Uuid::new_v4(),
            entity_type: "claims".to_string(),
            user_id: uuid::Uuid::new_v4(),
            hard_delete: false,
        };

        let ops = transform_soft_delete(&event);
        assert_eq!(ops.len(), 1);

        let op = &ops[0];
        assert!(op.typeql.contains("$e isa claim, has claim-id"));
        assert!(op
            .insert_clause
            .as_ref()
            .unwrap()
            .contains("lifecycle-state \"deleted\""));
    }

    #[test]
    fn test_soft_delete_entity_link() {
        let event = DeleteEvent {
            id: 1,
            entity_id: uuid::Uuid::new_v4(),
            entity_type: "entity_links".to_string(),
            user_id: uuid::Uuid::new_v4(),
            hard_delete: false,
        };

        let ops = transform_soft_delete(&event);
        assert_eq!(ops.len(), 1);

        let op = &ops[0];
        assert!(op.typeql.contains("$e isa entity-link, has link-id"));
        assert!(op
            .insert_clause
            .as_ref()
            .unwrap()
            .contains("lifecycle-state \"deleted\""));
    }

    #[test]
    fn test_user_purge_deletes_relations_first() {
        let user_id = uuid::Uuid::new_v4();
        let ops = transform_user_delete(user_id, 1);

        assert_eq!(ops.len(), 2);

        let op1 = &ops[0];
        let op2 = &ops[1];

        assert!(op1.typeql.contains("isa relation"));
        assert!(op2.typeql.contains("isa evidence-entity"));

        assert!(op1.is_delete_op());
        assert!(op2.is_delete_op());
    }

    #[test]
    fn test_relation_verification_query_generation() {
        let user_id = uuid::Uuid::new_v4();
        let query = generate_relation_verification_query(&user_id);

        // Verify the query structure
        assert!(query.contains("match"));
        assert!(query.contains("$rel isa relation"));
        assert!(query.contains("user-id"));
        assert!(query.contains("count"));
    }

    #[test]
    fn test_entity_verification_query_generation() {
        let user_id = uuid::Uuid::new_v4();
        let query = generate_entity_verification_query(&user_id);

        // Verify the query structure
        assert!(query.contains("match"));
        assert!(query.contains("$e isa entity"));
        assert!(query.contains("user-id"));
        assert!(query.contains("count"));
    }

    #[test]
    fn test_verification_query_escapes_user_id() {
        // Test with a UUID that gets escaped properly
        let user_id = uuid::Uuid::new_v4();
        let query = generate_relation_verification_query(&user_id);

        // The user_id should be in the query (escaped)
        let user_id_str = user_id.to_string();
        assert!(query.contains(&user_id_str));
    }

    #[test]
    fn test_create_user_purge_plan_includes_verification_queries() {
        let user_id = uuid::Uuid::new_v4();
        let staging_id = 123i64;

        let plan = create_user_purge_plan(user_id, staging_id);

        // Verify plan contains user_id
        assert_eq!(plan.user_id, user_id);
        assert_eq!(plan.staging_id, staging_id);

        // Verify delete operations exist
        assert_eq!(plan.delete_relation_ops.len(), 1);
        assert_eq!(plan.delete_entity_ops.len(), 1);

        // Verify relation delete operation
        let rel_op = &plan.delete_relation_ops[0];
        assert!(rel_op.typeql.contains("isa relation"));
        assert!(rel_op.typeql.contains("user-id"));
        assert!(rel_op.is_delete_op());

        // Verify entity delete operation
        let entity_op = &plan.delete_entity_ops[0];
        assert!(entity_op.typeql.contains("isa evidence-entity"));
        assert!(entity_op.typeql.contains("user-id"));
        assert!(entity_op.is_delete_op());

        // Verify verification queries are present and contain expected patterns
        assert!(plan.relation_verification_query.contains("match"));
        assert!(plan
            .relation_verification_query
            .contains("$rel isa relation"));
        assert!(plan.relation_verification_query.contains("user-id"));
        assert!(plan.relation_verification_query.contains("count"));

        assert!(plan.entity_verification_query.contains("match"));
        assert!(plan.entity_verification_query.contains("$e isa entity"));
        assert!(plan.entity_verification_query.contains("user-id"));
        assert!(plan.entity_verification_query.contains("count"));
    }

    #[test]
    fn test_user_purge_plan_verification_includes_user_id() {
        let user_id = uuid::Uuid::new_v4();
        let plan = create_user_purge_plan(user_id, 1);

        let user_id_str = user_id.to_string();

        // Verify user_id is in both verification queries
        assert!(
            plan.relation_verification_query.contains(&user_id_str),
            "Relation verification should contain user_id"
        );
        assert!(
            plan.entity_verification_query.contains(&user_id_str),
            "Entity verification should contain user_id"
        );
    }
}
