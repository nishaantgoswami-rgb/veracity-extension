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
    staging_id: i64,
) -> Result<Vec<TypeqlOp>> {
    let event = query_lifecycle_event(pg_pool, event_id).await?;

    let source = OpSource::new("evidence_lifecycle_events", event_id.to_string());
    let mut ops = Vec::with_capacity(2);

    let user_id_str = event.user_id.to_string();
    let transitioned_at_str = format_typedb_datetime(&event.transitioned_at);
    let reason_str = event
        .transition_reason
        .map(|r| escape_typeql_string(&r))
        .unwrap_or_default();

    let target_key_value = if let Some(ref target_id) = event.target_entity_id {
        (
            "entity-id".to_string(),
            target_id.to_string(),
            TypedbRefKind::EvidenceEntity,
        )
    } else if let Some(ref target_id) = event.target_claim_id {
        (
            "claim-id".to_string(),
            target_id.to_string(),
            TypedbRefKind::Claim,
        )
    } else if let Some(ref target_id) = event.target_link_id {
        (
            "link-id".to_string(),
            target_id.to_string(),
            TypedbRefKind::EntityLink,
        )
    } else {
        return Err(CdcError::MissingField {
            table: "evidence_lifecycle_events".to_string(),
            id: event_id.to_string(),
            field: "target_entity_id, target_claim_id, target_link_id".to_string(),
        });
    };

    let (target_attr, target_id, target_ref_kind) = target_key_value;
    let target_ref = TypedbRef::new(target_ref_kind.clone(), target_id.clone());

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
                    id: event_id.to_string(),
                    field: "actor_entity_id".to_string(),
                })?;

            let match_clause = format!(
                "$actor isa {}, has {} \"{}\"; $target isa {}, has {} \"{}\";",
                actor_type, actor_key_attr, actor_id, target_ref_kind, target_attr, target_id
            );

            let insert_clause = format!(
                "({}: $actor, {}: $target) isa {}, has transitioned-at {}, has transition-reason \"{}\", has user-id \"{}\";",
                role_actor,
                if target_ref_kind == TypedbRefKind::Claim { "asserted-claim" } else { "negated-evidence" },
                relation_type,
                transitioned_at_str,
                reason_str,
                user_id_str
            );

            let op1 = TypeqlOp::new(match_clause, source.clone())
                .with_insert(insert_clause)
                .with_dependency(target_ref.clone());

            let state_match = format!(
                "$e isa {}, has {} \"{}\", has lifecycle-state $s;",
                target_ref_kind, target_attr, target_id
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
                    id: event_id.to_string(),
                    field: "actor_entity_id".to_string(),
                })?;

            let match_clause = format!(
                "$actor isa {}, has {} \"{}\"; $target isa {}, has {} \"{}\";",
                actor_type, actor_key_attr, actor_id, target_ref_kind, target_attr, target_id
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
                user_id_str
            );

            let op1 = TypeqlOp::new(match_clause, source.clone())
                .with_insert(insert_clause)
                .with_dependency(target_ref.clone());

            let state_match = format!(
                "$e isa {}, has {} \"{}\", has lifecycle-state $s;",
                target_ref_kind, target_attr, target_id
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
}
