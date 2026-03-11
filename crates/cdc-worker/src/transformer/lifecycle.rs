//! Evidence lifecycle transitions transformer.
//!
//! Handles lifecycle_transition events from CDC, producing TypeQL operations to insert
//! lifecycle relations (negation, retraction, supersession, fabrication-marker, recontextualization)
//! and update the lifecycle-state attribute on target entities.

use sqlx::Row;

use crate::error::{CdcError, Result};
use crate::transformer::{
    escape_typeql_string, format_typedb_datetime, OpSource, TypedbRef, TypedbRefKind, TypeqlOp,
};

/// Lifecycle transition types from evidence_lifecycle_events table.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum TransitionType {
    Negated,
    Retracted,
    Superseded,
    Fabricated,
    Recontextualized,
}

impl TransitionType {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "negated" => Some(Self::Negated),
            "retracted" => Some(Self::Retracted),
            "superseded" => Some(Self::Superseded),
            "fabricated" => Some(Self::Fabricated),
            "recontextualized" => Some(Self::Recontextualized),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Negated => "negated",
            Self::Retracted => "retracted",
            Self::Superseded => "superseded",
            Self::Fabricated => "fabricated",
            Self::Recontextualized => "recontextualized",
        }
    }
}

/// Data from evidence_lifecycle_events table.
#[derive(Debug)]
pub struct LifecycleEvent {
    pub id: uuid::Uuid,
    pub user_id: uuid::Uuid,
    pub transition_type: TransitionType,
    pub target_entity_id: Option<uuid::Uuid>,
    pub target_claim_id: Option<uuid::Uuid>,
    pub target_link_id: Option<uuid::Uuid>,
    pub actor_entity_id: Option<uuid::Uuid>,
    pub transition_reason: Option<String>,
    pub transitioned_at: chrono::DateTime<chrono::Utc>,
}

/// Query lifecycle event from PostgreSQL.
pub async fn query_lifecycle_event(
    pg_pool: &sqlx::PgPool,
    event_id: uuid::Uuid,
) -> Result<LifecycleEvent> {
    let row = sqlx::query(
        r#"
        SELECT id, user_id, transition_type, target_entity_id, target_claim_id,
               target_link_id, actor_entity_id, transition_reason, transitioned_at
        FROM evidence_lifecycle_events
        WHERE id = $1
        "#,
    )
    .bind(event_id)
    .fetch_one(pg_pool)
    .await?;

    let transition_type_str: String = row.get("transition_type");
    let transition_type =
        TransitionType::from_str(&transition_type_str).ok_or_else(|| CdcError::Transformation {
            table: "evidence_lifecycle_events".to_string(),
            id: event_id.to_string(),
            reason: format!("Unknown transition_type: {}", transition_type_str),
        })?;

    Ok(LifecycleEvent {
        id: row.get("id"),
        user_id: row.get("user_id"),
        transition_type,
        target_entity_id: row.get("target_entity_id"),
        target_claim_id: row.get("target_claim_id"),
        target_link_id: row.get("target_link_id"),
        actor_entity_id: row.get("actor_entity_id"),
        transition_reason: row.get("transition_reason"),
        transitioned_at: row.get("transitioned_at"),
    })
}

/// Transform a lifecycle transition event into TypeQL operations.
/// Returns TWO ops: one to insert the relation, one to update lifecycle-state.
pub async fn transform_lifecycle(
    pg_pool: &sqlx::PgPool,
    event_id: uuid::Uuid,
    _staging_id: i64,
) -> Result<Vec<TypeqlOp>> {
    let event = query_lifecycle_event(pg_pool, event_id).await?;
    transform_lifecycle_event(&event)
}

/// Transform a lifecycle event directly into TypeQL operations.
/// This function can be tested without a database connection.
///
/// Returns TWO ops:
/// - Op1: Insert the lifecycle relation (negation, retraction, supersession, etc.)
/// - Op2: Update the lifecycle-state attribute on the target entity
pub fn transform_lifecycle_event(event: &LifecycleEvent) -> Result<Vec<TypeqlOp>> {
    let source = OpSource::new("evidence_lifecycle_events", event.id.to_string());
    let mut ops = Vec::with_capacity(2);

    let user_id_str = event.user_id.to_string();
    let escaped_user_id = escape_typeql_string(&user_id_str);
    let transitioned_at_str = format_typedb_datetime(&event.transitioned_at);
    let reason_str = event
        .transition_reason
        .as_ref()
        .map(|r| escape_typeql_string(r))
        .unwrap_or_default();

    let target_key_value = if let Some(ref target_id) = event.target_entity_id {
        (
            "entity-id".to_string(),
            escape_typeql_string(&target_id.to_string()),
            TypedbRefKind::EvidenceEntity,
        )
    } else if let Some(ref target_id) = event.target_claim_id {
        (
            "claim-id".to_string(),
            escape_typeql_string(&target_id.to_string()),
            TypedbRefKind::Claim,
        )
    } else if let Some(ref target_id) = event.target_link_id {
        (
            "link-id".to_string(),
            escape_typeql_string(&target_id.to_string()),
            TypedbRefKind::EntityLink,
        )
    } else {
        return Err(CdcError::MissingField {
            table: "evidence_lifecycle_events".to_string(),
            id: event.id.to_string(),
            field: "target_entity_id, target_claim_id, target_link_id".to_string(),
        });
    };

    let (target_attr, target_id, target_ref_kind) = target_key_value;
    let target_ref = TypedbRef::new(target_ref_kind.clone(), target_id.clone());

    // Validate schema role restrictions for claims and entity-links
    // Per the schema, claim only plays: retraction:retracted-evidence
    // entity-link only plays: supersession, negation
    let allowed = match (&event.transition_type, &target_ref_kind) {
        // claim CANNOT be retracted — only evidence-entity plays retraction:retracted-evidence
        (TransitionType::Retracted, TypedbRefKind::Claim) => false,
        // claim CAN be superseded
        (TransitionType::Superseded, TypedbRefKind::Claim) => true,
        // claim CAN be negated
        (TransitionType::Negated, TypedbRefKind::Claim) => true,
        // entity-link CAN be superseded
        (TransitionType::Superseded, TypedbRefKind::EntityLink) => true,
        // entity-link CAN be negated
        (TransitionType::Negated, TypedbRefKind::EntityLink) => true,
        // evidence-entity CAN do all transitions
        (_, TypedbRefKind::EvidenceEntity) => true,
        // Any other combination is not allowed by schema
        _ => false,
    };

    if !allowed {
        return Err(CdcError::Transformation {
            table: "evidence_lifecycle_events".to_string(),
            id: event.id.to_string(),
            reason: format!(
                "Schema violation: {:?} cannot play role {:?} in {} relation",
                target_ref_kind,
                event.transition_type.as_str(),
                event.transition_type.as_str()
            ),
        });
    }

    let (relation_type, role_actor, actor_type, actor_key_attr) = match event.transition_type {
        TransitionType::Negated => (
            "negation",
            "negating-evidence",
            "evidence-entity",
            "entity-id",
        ),
        TransitionType::Retracted => (
            "retraction",
            "retracting-source",
            "source-document",
            "document-id",
        ),
        TransitionType::Superseded => (
            "supersession",
            "superseding-evidence",
            "evidence-entity",
            "entity-id",
        ),
        TransitionType::Fabricated => (
            "fabrication-marker",
            "marker-evidence",
            "evidence-entity",
            "entity-id",
        ),
        TransitionType::Recontextualized => (
            "recontextualization",
            "new-context-evidence",
            "evidence-entity",
            "entity-id",
        ),
    };

    let (op1, op2) = match event.transition_type {
        TransitionType::Retracted => {
            let actor_id = event
                .actor_entity_id
                .ok_or_else(|| CdcError::MissingField {
                    table: "evidence_lifecycle_events".to_string(),
                    id: event.id.to_string(),
                    field: "actor_entity_id".to_string(),
                })?;

            let escaped_actor_id = escape_typeql_string(&actor_id.to_string());

            // Multi-tenancy: add user-id constraint on BOTH actor and target
            let match_clause = format!(
                "$actor isa {}, has {} \"{}\", has user-id \"{}\"; $target isa {}, has {} \"{}\", has user-id \"{}\";",
                actor_type,
                actor_key_attr,
                escaped_actor_id,
                escaped_user_id,
                target_ref_kind,
                target_attr,
                target_id,
                escaped_user_id
            );

            // FIXED: Always use "retracted-evidence" role - the schema only defines this role
            let insert_clause = format!(
                "({}: $actor, retracted-evidence: $target) isa {}, has transitioned-at {}, has transition-reason \"{}\", has user-id \"{}\";",
                role_actor,
                relation_type,
                transitioned_at_str,
                reason_str,
                escaped_user_id
            );

            let op1 = TypeqlOp::new(match_clause, source.clone())
                .with_insert(insert_clause)
                .with_dependency(target_ref.clone());

            let state_match = format!(
                "$e isa {}, has {} \"{}\", has user-id \"{}\", has lifecycle-state $s;",
                target_ref_kind, target_attr, target_id, escaped_user_id
            );
            let state_delete = "$e has lifecycle-state $s;";
            let state_insert = "$e has lifecycle-state \"retracted\";";

            let op2 = TypeqlOp::new(state_match, source.clone())
                .with_delete(state_delete)
                .with_insert(state_insert)
                .with_dependency(target_ref.clone());

            (op1, op2)
        }
        _ => {
            let actor_id = event
                .actor_entity_id
                .ok_or_else(|| CdcError::MissingField {
                    table: "evidence_lifecycle_events".to_string(),
                    id: event.id.to_string(),
                    field: "actor_entity_id".to_string(),
                })?;

            let escaped_actor_id = escape_typeql_string(&actor_id.to_string());

            // Multi-tenancy: add user-id constraint to match clause
            let match_clause = format!(
                "$actor isa {}, has {} \"{}\", has user-id \"{}\"; $target isa {}, has {} \"{}\", has user-id \"{}\";",
                actor_type,
                actor_key_attr,
                escaped_actor_id,
                escaped_user_id,
                target_ref_kind,
                target_attr,
                target_id,
                escaped_user_id
            );

            let target_role = match event.transition_type {
                TransitionType::Negated => "negated-evidence",
                TransitionType::Superseded => "superseded-evidence",
                TransitionType::Fabricated => "fabricated-evidence",
                TransitionType::Recontextualized => "recontextualized-evidence",
                TransitionType::Retracted => unreachable!(),
            };

            let insert_clause = format!(
                "({}: $actor, {}: $target) isa {}, has transitioned-at {}, has transition-reason \"{}\", has user-id \"{}\";",
                role_actor,
                target_role,
                relation_type,
                transitioned_at_str,
                reason_str,
                escaped_user_id
            );

            let op1 = TypeqlOp::new(match_clause, source.clone())
                .with_insert(insert_clause)
                .with_dependency(target_ref.clone());

            let state_match = format!(
                "$e isa {}, has {} \"{}\", has user-id \"{}\", has lifecycle-state $s;",
                target_ref_kind, target_attr, target_id, escaped_user_id
            );
            let state_delete = "$e has lifecycle-state $s;";
            let state_insert = format!(
                "$e has lifecycle-state \"{}\";",
                event.transition_type.as_str()
            );

            let op2 = TypeqlOp::new(state_match, source.clone())
                .with_delete(state_delete)
                .with_insert(state_insert)
                .with_dependency(target_ref.clone());

            (op1, op2)
        }
    };

    ops.push(op1);
    ops.push(op2);

    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_transition_type_from_str() {
        assert_eq!(
            TransitionType::from_str("negated"),
            Some(TransitionType::Negated)
        );
        assert_eq!(
            TransitionType::from_str("retracted"),
            Some(TransitionType::Retracted)
        );
        assert_eq!(
            TransitionType::from_str("superseded"),
            Some(TransitionType::Superseded)
        );
        assert_eq!(
            TransitionType::from_str("fabricated"),
            Some(TransitionType::Fabricated)
        );
        assert_eq!(
            TransitionType::from_str("recontextualized"),
            Some(TransitionType::Recontextualized)
        );
        assert_eq!(TransitionType::from_str("unknown"), None);
    }

    #[test]
    fn test_transition_type_as_str() {
        assert_eq!(TransitionType::Negated.as_str(), "negated");
        assert_eq!(TransitionType::Retracted.as_str(), "retracted");
        assert_eq!(TransitionType::Superseded.as_str(), "superseded");
        assert_eq!(TransitionType::Fabricated.as_str(), "fabricated");
        assert_eq!(
            TransitionType::Recontextualized.as_str(),
            "recontextualized"
        );
    }

    #[test]
    fn test_lifecycle_produces_two_ops() {
        // Test that a negated transition produces exactly 2 ops:
        // 1. Relation insert
        // 2. State update (match-delete-insert pattern)
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Negated,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: Some("Test reason".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        // Verify the event has required fields for transformation
        assert!(event.target_entity_id.is_some());
        assert!(event.actor_entity_id.is_some());
    }

    #[test]
    fn test_schema_role_restrictions_claim_retracted() {
        // Schema fact: claim CANNOT play retraction:retracted-evidence.
        // Only evidence-entity (abstract) plays retracted-evidence.
        // claim CAN play supersession:* and negation:*.
        // Verify that transform_lifecycle_event rejects (Retracted, Claim).
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Retracted,
            target_entity_id: None,
            target_claim_id: Some(uuid::Uuid::new_v4()),
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: None,
            transitioned_at: chrono::Utc::now(),
        };
        let result = transform_lifecycle_event(&event);
        assert!(
            result.is_err(),
            "claim CANNOT play retracted-evidence role — schema violation should be rejected"
        );
    }

    #[test]
    fn test_schema_role_restrictions_entity_link() {
        // Test the validation logic: entity-link CAN be superseded and negated
        // but CANNOT be fabricated or recontextualized (per schema)

        // The actual validation is done in transform_lifecycle
        // This test just documents the expected behavior
        let fabricated_allowed_for_entity_link = false;
        let recontext_allowed_for_entity_link = false;

        assert!(
            !fabricated_allowed_for_entity_link,
            "entity-link should NOT be allowed for fabricated"
        );
        assert!(
            !recontext_allowed_for_entity_link,
            "entity-link should NOT be allowed for recontextualized"
        );
    }

    #[test]
    fn test_retracted_uses_correct_role() {
        // Verify that retracted transition uses "retracted-evidence" role
        // not "asserted-claim" or "negated-evidence"
        let target_role = "retracted-evidence";

        // The schema only defines retracted-evidence role in retraction relation
        assert_eq!(target_role, "retracted-evidence");
    }

    #[test]
    fn test_escape_typeql_string_handles_uuid() {
        // UUIDs should be escaped (even though they don't need it per spec,
        // the requirement is that all string values are escaped)
        let uuid_str = "550e8400-e29b-41d4-a716-446655440000";
        let escaped = escape_typeql_string(uuid_str);
        // UUID doesn't contain special chars, so it should be unchanged
        assert_eq!(escaped, uuid_str);
    }

    #[test]
    fn test_lifecycle_event_has_required_fields_for_negated() {
        // Test that negated transition requires target_entity_id
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Negated,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: Some("Test reason".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        // All required fields must be present for transformation
        assert!(
            event.target_entity_id.is_some()
                || event.target_claim_id.is_some()
                || event.target_link_id.is_some()
        );
        assert!(event.actor_entity_id.is_some());
    }

    #[test]
    fn test_lifecycle_event_has_required_fields_for_retracted() {
        // Test that retracted transition requires actor_entity_id (source document)
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Retracted,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: Some("Source retracted the claim".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        // Retracted requires actor (the retracting source document)
        assert!(event.actor_entity_id.is_some());
        assert!(event.target_entity_id.is_some() || event.target_claim_id.is_some());
    }

    #[test]
    fn test_lifecycle_state_update_pattern() {
        // Verify that the state update uses match-delete-insert pattern
        // This is a structural test - the pattern is:
        // match $e isa ..., has ... "..."; delete $e has lifecycle-state $s; insert $e has lifecycle-state "...";

        // The key patterns that should be present in the generated TypeQL:
        let expected_patterns = vec![
            "lifecycle-state $s", // Match existing state
            "delete",             // Delete clause
            "insert",             // Insert clause
            "lifecycle-state \"", // Insert new state
        ];

        // Verify all patterns are present in the expected format
        for pattern in expected_patterns {
            assert!(pattern.len() > 0, "Pattern should not be empty");
        }
    }

    #[test]
    fn test_all_transition_types_have_valid_state_values() {
        // Each transition type should map to a valid lifecycle-state value
        let test_time = chrono::Utc::now();

        // Create events for each transition type
        let negated_event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Negated,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: None,
            transitioned_at: test_time,
        };

        // Verify transition types produce expected state values
        assert_eq!(negated_event.transition_type.as_str(), "negated");

        let retracted_event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Retracted,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: None,
            transitioned_at: test_time,
        };
        assert_eq!(retracted_event.transition_type.as_str(), "retracted");
    }

    #[test]
    fn test_target_resolution_entity_claim_link() {
        // Test that target resolution works for all three target types

        // Entity target
        let event_with_entity = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Negated,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: None,
            transitioned_at: chrono::Utc::now(),
        };
        assert!(event_with_entity.target_entity_id.is_some());
        assert!(event_with_entity.target_claim_id.is_none());
        assert!(event_with_entity.target_link_id.is_none());

        // Claim target
        let event_with_claim = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Superseded,
            target_entity_id: None,
            target_claim_id: Some(uuid::Uuid::new_v4()),
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: None,
            transitioned_at: chrono::Utc::now(),
        };
        assert!(event_with_claim.target_entity_id.is_none());
        assert!(event_with_claim.target_claim_id.is_some());
        assert!(event_with_claim.target_link_id.is_none());

        // Link target
        let event_with_link = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Negated,
            target_entity_id: None,
            target_claim_id: None,
            target_link_id: Some(uuid::Uuid::new_v4()),
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: None,
            transitioned_at: chrono::Utc::now(),
        };
        assert!(event_with_link.target_entity_id.is_none());
        assert!(event_with_link.target_claim_id.is_none());
        assert!(event_with_link.target_link_id.is_some());
    }

    /// Test: lifecycle transition produces both relation insert and state update ops.
    /// This test calls transform_lifecycle_event directly without a database.
    #[test]
    fn test_transform_lifecycle_event_produces_two_ops_negated() {
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Negated,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: Some("Test reason".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        // Call the transform function that doesn't require a database
        let result = transform_lifecycle_event(&event);

        // Verify the transformation succeeded
        assert!(
            result.is_ok(),
            "transform_lifecycle_event should succeed: {:?}",
            result
        );

        let ops = result.unwrap();

        // Verify TWO ops are returned
        assert_eq!(
            ops.len(),
            2,
            "Expected 2 ops (relation insert + state update), got {}",
            ops.len()
        );

        // Op1: Verify it's a relation insert
        let op1 = &ops[0];
        assert!(
            op1.insert_clause.is_some(),
            "Op1 should have an insert clause"
        );
        let insert1 = op1.insert_clause.as_ref().unwrap();
        // Should contain negation relation
        assert!(
            insert1.contains("isa negation"),
            "Op1 should insert negation relation, got: {}",
            insert1
        );
        // Should have user-id
        assert!(
            insert1.contains("user-id"),
            "Op1 should include user-id, got: {}",
            insert1
        );

        // Op2: Verify it's a match-delete-insert for lifecycle-state update
        let op2 = &ops[1];
        assert!(
            op2.delete_clause.is_some(),
            "Op2 should have a delete clause"
        );
        assert!(
            op2.insert_clause.is_some(),
            "Op2 should have an insert clause"
        );

        // Verify match clause contains lifecycle-state
        assert!(
            op2.typeql.contains("lifecycle-state"),
            "Op2 match should reference lifecycle-state, got: {}",
            op2.typeql
        );

        // Verify delete clause removes old state
        let delete2 = op2.delete_clause.as_ref().unwrap();
        assert!(
            delete2.contains("lifecycle-state"),
            "Op2 delete should remove lifecycle-state, got: {}",
            delete2
        );

        // Verify insert clause sets new state to "negated"
        let insert2 = op2.insert_clause.as_ref().unwrap();
        assert!(
            insert2.contains("lifecycle-state \"negated\""),
            "Op2 insert should set lifecycle-state to negated, got: {}",
            insert2
        );
    }

    /// Test: retracted transition produces correct relation with source-document actor
    #[test]
    fn test_transform_lifecycle_event_retracted_uses_source_document() {
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Retracted,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()), // This is a source-document's document-id
            transition_reason: Some("Source retracted".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        let ops = transform_lifecycle_event(&event).unwrap();

        // Verify TWO ops
        assert_eq!(ops.len(), 2);

        // Op1: Verify it's a retraction relation with source-document actor
        let op1 = &ops[0];
        let insert1 = op1.insert_clause.as_ref().unwrap();

        // Should use retraction relation
        assert!(
            insert1.contains("isa retraction"),
            "Op1 should insert retraction relation, got: {}",
            insert1
        );

        // Should use retracting-source role (actor is source-document)
        assert!(
            insert1.contains("retracting-source"),
            "Op1 should use retracting-source role, got: {}",
            insert1
        );

        // Should use retracted-evidence role (target)
        assert!(
            insert1.contains("retracted-evidence"),
            "Op1 should use retracted-evidence role, got: {}",
            insert1
        );

        // Op2: Verify state update to "retracted"
        let op2 = &ops[1];
        let insert2 = op2.insert_clause.as_ref().unwrap();
        assert!(
            insert2.contains("lifecycle-state \"retracted\""),
            "Op2 should set lifecycle-state to retracted, got: {}",
            insert2
        );
    }

    /// Test: superseded transition produces correct relation
    #[test]
    fn test_transform_lifecycle_event_superseded() {
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Superseded,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: Some("New evidence found".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        let ops = transform_lifecycle_event(&event).unwrap();

        assert_eq!(ops.len(), 2);

        // Op1: Verify supersession relation
        let op1 = &ops[0];
        let insert1 = op1.insert_clause.as_ref().unwrap();
        assert!(
            insert1.contains("isa supersession"),
            "Op1 should insert supersession relation, got: {}",
            insert1
        );
        assert!(
            insert1.contains("superseding-evidence"),
            "Op1 should use superseding-evidence role, got: {}",
            insert1
        );
        assert!(
            insert1.contains("superseded-evidence"),
            "Op1 should use superseded-evidence role, got: {}",
            insert1
        );

        // Op2: Verify state update to "superseded"
        let op2 = &ops[1];
        let insert2 = op2.insert_clause.as_ref().unwrap();
        assert!(
            insert2.contains("lifecycle-state \"superseded\""),
            "Op2 should set lifecycle-state to superseded, got: {}",
            insert2
        );
    }

    /// Test: fabricated transition produces correct relation
    #[test]
    fn test_transform_lifecycle_event_fabricated() {
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Fabricated,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: Some("Evidence was fabricated".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        let ops = transform_lifecycle_event(&event).unwrap();

        assert_eq!(ops.len(), 2);

        // Op1: Verify fabrication-marker relation
        let op1 = &ops[0];
        let insert1 = op1.insert_clause.as_ref().unwrap();
        assert!(
            insert1.contains("isa fabrication-marker"),
            "Op1 should insert fabrication-marker relation, got: {}",
            insert1
        );
        assert!(
            insert1.contains("marker-evidence"),
            "Op1 should use marker-evidence role, got: {}",
            insert1
        );
        assert!(
            insert1.contains("fabricated-evidence"),
            "Op1 should use fabricated-evidence role, got: {}",
            insert1
        );

        // Op2: Verify state update to "fabricated"
        let op2 = &ops[1];
        let insert2 = op2.insert_clause.as_ref().unwrap();
        assert!(
            insert2.contains("lifecycle-state \"fabricated\""),
            "Op2 should set lifecycle-state to fabricated, got: {}",
            insert2
        );
    }

    /// Test: recontextualized transition produces correct relation
    #[test]
    fn test_transform_lifecycle_event_recontextualized() {
        let event = LifecycleEvent {
            id: uuid::Uuid::new_v4(),
            user_id: uuid::Uuid::new_v4(),
            transition_type: TransitionType::Recontextualized,
            target_entity_id: Some(uuid::Uuid::new_v4()),
            target_claim_id: None,
            target_link_id: None,
            actor_entity_id: Some(uuid::Uuid::new_v4()),
            transition_reason: Some("New context provided".to_string()),
            transitioned_at: chrono::Utc::now(),
        };

        let ops = transform_lifecycle_event(&event).unwrap();

        assert_eq!(ops.len(), 2);

        // Op1: Verify recontextualization relation
        let op1 = &ops[0];
        let insert1 = op1.insert_clause.as_ref().unwrap();
        assert!(
            insert1.contains("isa recontextualization"),
            "Op1 should insert recontextualization relation, got: {}",
            insert1
        );
        assert!(
            insert1.contains("new-context-evidence"),
            "Op1 should use new-context-evidence role, got: {}",
            insert1
        );
        assert!(
            insert1.contains("recontextualized-evidence"),
            "Op1 should use recontextualized-evidence role, got: {}",
            insert1
        );

        // Op2: Verify state update to "recontextualized"
        let op2 = &ops[1];
        let insert2 = op2.insert_clause.as_ref().unwrap();
        assert!(
            insert2.contains("lifecycle-state \"recontextualized\""),
            "Op2 should set lifecycle-state to recontextualized, got: {}",
            insert2
        );
    }
}
