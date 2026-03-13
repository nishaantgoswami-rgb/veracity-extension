//! TypeDB Write Operations
//!
//! Provides write operations for the Research Graph in TypeDB.
//! Each function acquires a write transaction, constructs TypeQL insert/delete
//! via QueryBuilder, commits on success, and rolls back on error.

use veracity_typedb::{QueryBuilder, TypeDbPool};

use super::QueryRouterError;

const ANNOTATION_TARGET_ALLOWLIST: &[&str] = &[
    "research-question",
    "working-theory",
    "reasoning-step",
    "evidence-entity",
    "claim",
    "source-document",
    "event",
];

const TARGET_TYPE_TO_KEY_ATTR: &[(&str, &str)] = &[
    ("research-question", "question-id"),
    ("working-theory", "theory-id"),
    ("reasoning-step", "step-id"),
    ("evidence-entity", "entity-id"),
    ("claim", "claim-id"),
    ("source-document", "entity-id"),
    ("event", "entity-id"),
];

fn escape_text(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Format a chrono UTC datetime as a TypeDB datetime literal (ISO 8601, no timezone suffix).
fn fmt_dt(dt: &chrono::DateTime<chrono::Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn get_key_attribute_for_target(target_type: &str) -> Option<&'static str> {
    TARGET_TYPE_TO_KEY_ATTR
        .iter()
        .find(|(t, _)| *t == target_type)
        .map(|(_, attr)| *attr)
}

fn validate_target_type(target_type: &str) -> Result<(), QueryRouterError> {
    if ANNOTATION_TARGET_ALLOWLIST.contains(&target_type) {
        Ok(())
    } else {
        Err(QueryRouterError::InvalidQuery(format!(
            "Invalid target_type '{}'. Allowed: {:?}",
            target_type, ANNOTATION_TARGET_ALLOWLIST
        )))
    }
}

/// Create a new research question in a workspace.
///
/// Links the question to the workspace and optionally to a parent question
/// for recursive question decomposition. Returns the generated question ID.
pub async fn create_research_question(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
    question_text: &str,
    parent_question_id: Option<&str>,
) -> Result<String, QueryRouterError> {
    let question_id = uuid::Uuid::new_v4().to_string();
    let escaped_text = escape_text(question_text);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let now = fmt_dt(&chrono::Utc::now());
    let insert_question = builder.insert_query(&format!(
        "$q isa research-question, has question-id \"{}\", has question-text \"{}\", has workspace-id \"{}\", has user-id $uid, has asked-at {}, has created-at {};",
        question_id, escaped_text, workspace_id, now, now
    ));
    if let Err(e) = tx.execute(&insert_question).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    if let Some(parent_id) = parent_question_id {
        let insert_rel = builder.match_query(&format!(
            "$q isa research-question, has question-id \"{}\", has user-id $uid; \
             $parent isa research-question, has question-id \"{}\", has user-id $uid; \
             insert (parent-question: $parent, sub-question: $q) isa question-decomposition, has user-id $uid;",
            question_id, parent_id
        ));
        if let Err(e) = tx.execute(&insert_rel).await {
            let _ = tx.rollback().await;
            return Err(QueryRouterError::TypeDB(e.to_string()));
        }
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(question_id)
}

/// Create a new working theory in a workspace.
///
/// Returns the generated theory ID.
pub async fn create_working_theory(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
    theory_text: &str,
) -> Result<String, QueryRouterError> {
    let theory_id = uuid::Uuid::new_v4().to_string();
    let escaped_text = escape_text(theory_text);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let now = fmt_dt(&chrono::Utc::now());
    let insert_theory = builder.insert_query(&format!(
        "$t isa working-theory, has theory-id \"{}\", has theory-text \"{}\", has theory-status \"active\", has workspace-id \"{}\", has user-id $uid, has created-at {};",
        theory_id, escaped_text, workspace_id, now
    ));
    if let Err(e) = tx.execute(&insert_theory).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(theory_id)
}

/// Update an existing working theory's text and/or status.
///
/// Uses DELETE + INSERT pattern since TypeDB 3.x doesn't have update_query.
pub async fn update_working_theory(
    typedb: &TypeDbPool,
    theory_id: &str,
    user_id: &str,
    theory_text: Option<&str>,
    status: Option<&str>,
) -> Result<(), QueryRouterError> {
    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    if let Some(new_text) = theory_text {
        let escaped_text = escape_text(new_text);

        let del_text = builder.delete_query(
            &format!(
                "$t isa working-theory, has theory-id \"{}\", has user-id $uid, has theory-text $old;",
                theory_id
            ),
            "$t has $old;",
        );
        if let Err(e) = tx.execute(&del_text).await {
            let _ = tx.rollback().await;
            return Err(QueryRouterError::TypeDB(e.to_string()));
        }

        let ins_text = builder.match_query(&format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; insert $t has theory-text \"{}\";",
            theory_id, escaped_text
        ));
        if let Err(e) = tx.execute(&ins_text).await {
            let _ = tx.rollback().await;
            return Err(QueryRouterError::TypeDB(e.to_string()));
        }
    }

    if let Some(new_status) = status {
        let escaped_status = escape_text(new_status);

        let del_status = builder.delete_query(
            &format!(
                "$t isa working-theory, has theory-id \"{}\", has user-id $uid, has theory-status $old;",
                theory_id
            ),
            "$t has $old;",
        );
        if let Err(e) = tx.execute(&del_status).await {
            let _ = tx.rollback().await;
            return Err(QueryRouterError::TypeDB(e.to_string()));
        }

        let ins_status = builder.match_query(&format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; insert $t has theory-status \"{}\";",
            theory_id, escaped_status
        ));
        if let Err(e) = tx.execute(&ins_status).await {
            let _ = tx.rollback().await;
            return Err(QueryRouterError::TypeDB(e.to_string()));
        }
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Link a theory to a piece of evidence with a qualification.
pub async fn link_theory_to_evidence(
    typedb: &TypeDbPool,
    workspace_id: &str,
    theory_id: &str,
    evidence_id: &str,
    user_id: &str,
    qualification: &str,
) -> Result<(), QueryRouterError> {
    let escaped_qual = escape_text(qualification);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let now = fmt_dt(&chrono::Utc::now());
    let query = builder.match_query(&format!(
        "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
         $e isa evidence-entity, has entity-id \"{}\", has user-id $uid; \
         insert (theory: $t, evidence: $e) isa theory-evidence-link, has qualification \"{}\", has user-id $uid, has workspace-id \"{}\", has created-at {};",
        theory_id, evidence_id, escaped_qual, workspace_id, now
    ));
    if let Err(e) = tx.execute(&query).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Link a theory to a research question it addresses.
pub async fn link_theory_to_question(
    typedb: &TypeDbPool,
    workspace_id: &str,
    theory_id: &str,
    question_id: &str,
    user_id: &str,
) -> Result<(), QueryRouterError> {
    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = builder.match_query(&format!(
        "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
         $q isa research-question, has question-id \"{}\", has user-id $uid; \
         insert (addressing-theory: $t, addressed-question: $q) isa theory-addresses-question, has user-id $uid, has workspace-id \"{}\";",
        theory_id, question_id, workspace_id
    ));
    if let Err(e) = tx.execute(&query).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Create a relationship between two theories.
pub async fn create_theory_relationship(
    typedb: &TypeDbPool,
    workspace_id: &str,
    theory_id: &str,
    related_theory_id: &str,
    user_id: &str,
    relationship_type: &str,
) -> Result<(), QueryRouterError> {
    let escaped_type = escape_text(relationship_type);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = builder.match_query(&format!(
        "$t1 isa working-theory, has theory-id \"{}\", has user-id $uid; \
         $t2 isa working-theory, has theory-id \"{}\", has user-id $uid; \
         insert (primary-theory: $t1, secondary-theory: $t2) isa theory-relationship, has relationship-type \"{}\", has user-id $uid, has workspace-id \"{}\";",
        theory_id, related_theory_id, escaped_type, workspace_id
    ));
    if let Err(e) = tx.execute(&query).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Add a reasoning step to a theory's reasoning chain.
///
/// Returns the generated step ID.
pub async fn add_reasoning_step(
    typedb: &TypeDbPool,
    workspace_id: &str,
    theory_id: &str,
    user_id: &str,
    step_text: &str,
    chain_position: i64,
) -> Result<String, QueryRouterError> {
    let step_id = uuid::Uuid::new_v4().to_string();
    let escaped_text = escape_text(step_text);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let now = fmt_dt(&chrono::Utc::now());
    let insert_step = builder.insert_query(&format!(
        "$s isa reasoning-step, has step-id \"{}\", has step-text \"{}\", has step-order {}, has workspace-id \"{}\", has user-id $uid, has created-at {};",
        step_id, escaped_text, chain_position, workspace_id, now
    ));
    if let Err(e) = tx.execute(&insert_step).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let insert_rel = builder.match_query(&format!(
        "$s isa reasoning-step, has step-id \"{}\", has user-id $uid; \
         $t isa working-theory, has theory-id \"{}\", has user-id $uid; \
         insert (anchor: $t, anchored-step: $s) isa step-anchored-by, has user-id $uid;",
        step_id, theory_id
    ));
    if let Err(e) = tx.execute(&insert_rel).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(step_id)
}

/// Create a user annotation on any target entity.
///
/// Returns the generated annotation ID.
pub async fn create_annotation(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
    target_id: &str,
    target_type: &str,
    annotation_text: &str,
) -> Result<String, QueryRouterError> {
    validate_target_type(target_type)?;

    let key_attr = get_key_attribute_for_target(target_type).ok_or_else(|| {
        QueryRouterError::InvalidQuery(format!("Unknown target type: {}", target_type))
    })?;

    let annotation_id = uuid::Uuid::new_v4().to_string();
    let escaped_text = escape_text(annotation_text);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let now = fmt_dt(&chrono::Utc::now());
    let insert_annotation = builder.insert_query(&format!(
        "$a isa user-annotation, has annotation-id \"{}\", has annotation-text \"{}\", has workspace-id \"{}\", has user-id $uid, has created-at {};",
        annotation_id, escaped_text, workspace_id, now
    ));
    if let Err(e) = tx.execute(&insert_annotation).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let insert_rel = builder.match_query(&format!(
        "$a isa user-annotation, has annotation-id \"{}\", has user-id $uid; \
         $t isa {}, has {} \"{}\", has user-id $uid; \
         insert (annotation: $a, target: $t) isa annotation-on, has user-id $uid;",
        annotation_id, target_type, key_attr, target_id
    ));
    if let Err(e) = tx.execute(&insert_rel).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(annotation_id)
}

/// Record an LLM interaction and its produced artifacts in a single transaction.
///
/// Note: `research-question` does not play `interaction-produced:produced-artifact` in the
/// schema, so `produced_question_ids` is accepted for API compatibility but ignored.
/// `working-theory` and `reasoning-step` both play that role and are linked here.
pub async fn record_llm_interaction(
    typedb: &TypeDbPool,
    interaction_id: &str,
    workspace_id: &str,
    user_id: &str,
    produced_theory_ids: &[String],
    _produced_question_ids: &[String],
    produced_step_ids: &[String],
) -> Result<(), QueryRouterError> {
    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let now = fmt_dt(&chrono::Utc::now());
    let interaction_query = builder.insert_query(&format!(
        "$i isa llm-interaction, has interaction-id \"{}\", has workspace-id \"{}\", has user-id $uid, has created-at {};",
        interaction_id, workspace_id, now
    ));
    if let Err(e) = tx.execute(&interaction_query).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    for theory_id in produced_theory_ids {
        let theory_link = builder.match_query(&format!(
            "$i isa llm-interaction, has interaction-id \"{}\", has user-id $uid; \
             $t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             insert (interaction: $i, produced-artifact: $t) isa interaction-produced, has user-id $uid;",
            interaction_id, theory_id
        ));
        if let Err(e) = tx.execute(&theory_link).await {
            let _ = tx.rollback().await;
            return Err(QueryRouterError::TypeDB(e.to_string()));
        }
    }

    for step_id in produced_step_ids {
        let step_link = builder.match_query(&format!(
            "$i isa llm-interaction, has interaction-id \"{}\", has user-id $uid; \
             $s isa reasoning-step, has step-id \"{}\", has user-id $uid; \
             insert (interaction: $i, produced-artifact: $s) isa interaction-produced, has user-id $uid;",
            interaction_id, step_id
        ));
        if let Err(e) = tx.execute(&step_link).await {
            let _ = tx.rollback().await;
            return Err(QueryRouterError::TypeDB(e.to_string()));
        }
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Delete a working theory and all its associated relations.
///
/// Uses 7 separate delete queries in one transaction:
/// 1. Delete evidence links
/// 2. Delete question links
/// 3. Delete theory-relationship relations (both primary and secondary)
/// 4. Delete step-anchored-by relations (reasoning steps anchored to theory)
/// 5. Delete annotation-on relations (annotations on theory)
/// 6. Delete interaction-produced relations (LLM provenance links)
/// 7. Delete the theory entity
pub async fn delete_working_theory(
    typedb: &TypeDbPool,
    theory_id: &str,
    user_id: &str,
) -> Result<(), QueryRouterError> {
    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let del_evidence = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $link isa theory-evidence-link, links (theory: $t);",
            theory_id
        ),
        "$link;",
    );
    if let Err(e) = tx.execute(&del_evidence).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let del_question = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $q isa theory-addresses-question, links (addressing-theory: $t);",
            theory_id
        ),
        "$q;",
    );
    if let Err(e) = tx.execute(&del_question).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let del_rel_primary = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $rel isa theory-relationship, links (primary-theory: $t);",
            theory_id
        ),
        "$rel;",
    );
    if let Err(e) = tx.execute(&del_rel_primary).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let del_rel_secondary = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $rel isa theory-relationship, links (secondary-theory: $t);",
            theory_id
        ),
        "$rel;",
    );
    if let Err(e) = tx.execute(&del_rel_secondary).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let del_step_anchored = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $rel isa step-anchored-by, links (anchor: $t);",
            theory_id
        ),
        "$rel;",
    );
    if let Err(e) = tx.execute(&del_step_anchored).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let del_annotation = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $rel isa annotation-on, links (target: $t);",
            theory_id
        ),
        "$rel;",
    );
    if let Err(e) = tx.execute(&del_annotation).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let del_interaction = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $rel isa interaction-produced, links (produced-artifact: $t);",
            theory_id
        ),
        "$rel;",
    );
    if let Err(e) = tx.execute(&del_interaction).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let del_theory = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid;",
            theory_id
        ),
        "$t;",
    );
    if let Err(e) = tx.execute(&del_theory).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Unlink a piece of evidence from a working theory.
///
/// Deletes the `theory-evidence-link` relation connecting the given theory and evidence.
pub async fn unlink_theory_from_evidence(
    typedb: &TypeDbPool,
    theory_id: &str,
    evidence_id: &str,
    user_id: &str,
) -> Result<(), QueryRouterError> {
    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = builder.delete_query(
        &format!(
            "$t isa working-theory, has theory-id \"{}\", has user-id $uid; \
             $ev isa evidence-entity, has entity-id \"{}\", has user-id $uid; \
             $link isa theory-evidence-link, links (theory: $t, evidence: $ev);",
            theory_id, evidence_id
        ),
        "$link;",
    );
    if let Err(e) = tx.execute(&query).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Add a reasoning step anchored to either a working theory or a research question.
///
/// `anchor_type` must be `"working-theory"` or `"research-question"`.
/// Returns the generated step ID.
pub async fn add_reasoning_step_anchored(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
    step_text: &str,
    step_order: u32,
    anchor_id: &str,
    anchor_type: &str,
) -> Result<String, QueryRouterError> {
    let (anchor_type_str, anchor_id_attr) = match anchor_type {
        "working-theory" => ("working-theory", "theory-id"),
        "research-question" => ("research-question", "question-id"),
        other => {
            return Err(QueryRouterError::InvalidQuery(format!(
                "Invalid anchor_type '{}'. Expected 'working-theory' or 'research-question'",
                other
            )))
        }
    };

    let step_id = uuid::Uuid::new_v4().to_string();
    let escaped_text = escape_text(step_text);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let now = fmt_dt(&chrono::Utc::now());
    let insert_step = builder.insert_query(&format!(
        "$s isa reasoning-step, has step-id \"{}\", has step-text \"{}\", has step-order {}, has workspace-id \"{}\", has user-id $uid, has created-at {};",
        step_id, escaped_text, step_order, workspace_id, now
    ));
    if let Err(e) = tx.execute(&insert_step).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    let insert_anchor = builder.match_query(&format!(
        "$s isa reasoning-step, has step-id \"{}\", has user-id $uid; \
         $anchor isa {}, has {} \"{}\", has user-id $uid; \
         insert (anchored-step: $s, anchor: $anchor) isa step-anchored-by, has user-id $uid;",
        step_id, anchor_type_str, anchor_id_attr, anchor_id
    ));
    if let Err(e) = tx.execute(&insert_anchor).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(step_id)
}

/// Link two reasoning steps in sequence using a `reasoning-chain` relation.
pub async fn chain_reasoning_step(
    typedb: &TypeDbPool,
    prior_step_id: &str,
    next_step_id: &str,
    user_id: &str,
) -> Result<(), QueryRouterError> {
    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let query = builder.match_query(&format!(
        "$prior isa reasoning-step, has step-id \"{}\", has user-id $uid; \
         $next isa reasoning-step, has step-id \"{}\", has user-id $uid; \
         insert (prior-step: $prior, next-step: $next) isa reasoning-chain, has user-id $uid;",
        prior_step_id, next_step_id
    ));
    if let Err(e) = tx.execute(&query).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(())
}

/// Create a workspace anchor node in TypeDB and link it to a new root research question.
///
/// Returns the generated anchor question ID.
pub async fn create_workspace_anchor(
    typedb: &TypeDbPool,
    workspace_id: &str,
    user_id: &str,
    anchor_question_text: &str,
) -> Result<String, QueryRouterError> {
    let question_id = uuid::Uuid::new_v4().to_string();
    let escaped_text = escape_text(anchor_question_text);

    let tx = typedb
        .write_transaction()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    let builder = QueryBuilder::for_user_result(user_id)
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    // Insert workspace node.
    let insert_ws = builder.insert_query(&format!(
        "$ws isa workspace, has workspace-id \"{}\", has user-id $uid;",
        workspace_id
    ));
    if let Err(e) = tx.execute(&insert_ws).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    // Insert anchor question.
    let now_q = fmt_dt(&chrono::Utc::now());
    let insert_q = builder.insert_query(&format!(
        "$q isa research-question, has question-id \"{}\", has workspace-id \"{}\", has user-id $uid, has question-text \"{}\", has asked-at {}, has created-at {};",
        question_id, workspace_id, escaped_text, now_q, now_q
    ));
    if let Err(e) = tx.execute(&insert_q).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    // Link workspace to anchor question.
    let link = builder.match_query(&format!(
        "$ws isa workspace, has workspace-id \"{}\", has user-id $uid; \
         $q isa research-question, has question-id \"{}\", has user-id $uid; \
         insert (anchored-workspace: $ws, anchor-question: $q) isa workspace-anchored-by, has user-id $uid;",
        workspace_id, question_id
    ));
    if let Err(e) = tx.execute(&link).await {
        let _ = tx.rollback().await;
        return Err(QueryRouterError::TypeDB(e.to_string()));
    }

    tx.commit()
        .await
        .map_err(|e| QueryRouterError::TypeDB(e.to_string()))?;

    Ok(question_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_UUID: &str = "550e8400-e29b-41d4-a716-446655440000";
    const TEST_WORKSPACE: &str = "workspace-123";

    #[test]
    fn test_escape_text_escapes_quotes() {
        let input = "Hello \"World\"";
        let result = escape_text(input);
        assert_eq!(result, "Hello \\\"World\\\"");
    }

    #[test]
    fn test_escape_text_preserves_normal_text() {
        let input = "Hello World";
        let result = escape_text(input);
        assert_eq!(result, "Hello World");
    }

    #[test]
    fn test_escape_text_handles_multiple_quotes() {
        let input = "He said \"hello\" and \"goodbye\"";
        let result = escape_text(input);
        assert_eq!(result, "He said \\\"hello\\\" and \\\"goodbye\\\"");
    }

    #[test]
    fn test_escape_text_escapes_backslashes() {
        let input = "path\\to\\file";
        let result = escape_text(input);
        assert_eq!(result, "path\\\\to\\\\file");
    }

    #[test]
    fn test_escape_text_escapes_backslash_before_quote() {
        // Ensure backslash is escaped before quote, not after, to produce valid TypeQL.
        let input = "ends with backslash\\\"";
        let result = escape_text(input);
        assert_eq!(result, "ends with backslash\\\\\\\"");
    }
}
