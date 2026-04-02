//! Knowledge Graph repository — sqlx persistence for KG nodes and edges.

use sqlx::PgPool;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use veracity_core::analysis::{find_matching_label, DeduplicationConfig, LabelMatchKind};

use crate::models::focus::{KgEdge, KgNode};

/// Generate a KG node ID: `kgn_{timestamp}_{hex6}`.
fn generate_node_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let hex = &Uuid::new_v4().to_string().replace('-', "")[..6];
    format!("kgn_{ts}_{hex}")
}

/// Generate a KG edge ID: `kge_{timestamp}_{hex6}`.
fn generate_edge_id() -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let hex = &Uuid::new_v4().to_string().replace('-', "")[..6];
    format!("kge_{ts}_{hex}")
}

// ── Nodes ──

/// Create a new KG node.
#[allow(clippy::too_many_arguments)]
pub async fn create_node(
    pool: &PgPool,
    focus_id: &str,
    label: &str,
    node_type: &str,
    display_name: Option<&str>,
    confidence_score: f32,
    confidence_level: &str,
    provenance_type: &str,
    provenance_id: Option<&str>,
    metadata: Option<&serde_json::Value>,
) -> Result<KgNode, sqlx::Error> {
    let id = generate_node_id();
    let meta = metadata
        .cloned()
        .unwrap_or_else(|| serde_json::json!({}));
    sqlx::query_as::<_, KgNode>(
        r#"
        INSERT INTO kg_nodes (
            id, focus_id, label, node_type, display_name,
            confidence_score, confidence_level,
            provenance_type, provenance_id, metadata
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING *
        "#,
    )
    .bind(&id)
    .bind(focus_id)
    .bind(label)
    .bind(node_type)
    .bind(display_name)
    .bind(confidence_score)
    .bind(confidence_level)
    .bind(provenance_type)
    .bind(provenance_id)
    .bind(meta)
    .fetch_one(pool)
    .await
}

/// List KG nodes for a focus, optionally filtered by node_type.
pub async fn list_nodes(
    pool: &PgPool,
    focus_id: &str,
    node_type: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<KgNode>, sqlx::Error> {
    if let Some(nt) = node_type {
        sqlx::query_as::<_, KgNode>(
            r#"
            SELECT * FROM kg_nodes
            WHERE focus_id = $1 AND node_type = $2
            ORDER BY created_at DESC
            LIMIT $3 OFFSET $4
            "#,
        )
        .bind(focus_id)
        .bind(nt)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    } else {
        sqlx::query_as::<_, KgNode>(
            r#"
            SELECT * FROM kg_nodes
            WHERE focus_id = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(focus_id)
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
    }
}

/// Update a KG node. Only updates non-None fields.
#[allow(clippy::too_many_arguments)]
pub async fn update_node(
    pool: &PgPool,
    focus_id: &str,
    node_id: &str,
    label: Option<&str>,
    display_name: Option<&str>,
    confidence_score: Option<f32>,
    confidence_level: Option<&str>,
    metadata: Option<&serde_json::Value>,
) -> Result<Option<KgNode>, sqlx::Error> {
    sqlx::query_as::<_, KgNode>(
        r#"
        UPDATE kg_nodes
        SET label = COALESCE($3, label),
            display_name = COALESCE($4, display_name),
            confidence_score = COALESCE($5, confidence_score),
            confidence_level = COALESCE($6, confidence_level),
            metadata = COALESCE($7, metadata),
            updated_at = NOW()
        WHERE id = $1 AND focus_id = $2
        RETURNING *
        "#,
    )
    .bind(node_id)
    .bind(focus_id)
    .bind(label)
    .bind(display_name)
    .bind(confidence_score)
    .bind(confidence_level)
    .bind(metadata)
    .fetch_optional(pool)
    .await
}

/// Delete a KG node (CASCADE deletes edges). Returns true if deleted.
pub async fn delete_node(
    pool: &PgPool,
    focus_id: &str,
    node_id: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM kg_nodes WHERE id = $1 AND focus_id = $2")
        .bind(node_id)
        .bind(focus_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

// ── Dedup-aware node creation ──

/// Result of a dedup-aware node creation: either a new node was created,
/// or an existing node was found and optionally updated (merged).
#[derive(Debug)]
#[allow(dead_code)]
pub enum CreateNodeOutcome {
    /// A brand-new node was created (no match found).
    Created(KgNode),
    /// An existing node matched; its confidence was updated if the new value was higher.
    Merged {
        node: KgNode,
        match_kind: String,
    },
}

/// Create a KG node with entity deduplication.
///
/// Before inserting, checks existing nodes of the same `node_type` within the
/// focus for label similarity using the three-rule strategy (exact, substring,
/// Jaro-Winkler). If a match is found, the existing node is returned (with
/// updated confidence if the incoming value is higher). If no match, a new
/// node is created.
///
/// Pass `dedup_config: None` to use default settings (enabled, threshold 0.92).
/// Pass a config with `enabled: false` to skip dedup entirely (bulk imports).
#[allow(clippy::too_many_arguments)]
pub async fn create_node_dedup(
    pool: &PgPool,
    focus_id: &str,
    label: &str,
    node_type: &str,
    display_name: Option<&str>,
    confidence_score: f32,
    confidence_level: &str,
    provenance_type: &str,
    provenance_id: Option<&str>,
    metadata: Option<&serde_json::Value>,
    dedup_config: Option<&DeduplicationConfig>,
) -> Result<CreateNodeOutcome, sqlx::Error> {
    let default_config = DeduplicationConfig::default();
    let config = dedup_config.unwrap_or(&default_config);

    if config.enabled {
        // Fetch existing nodes of the same type in this focus
        let existing_nodes: Vec<KgNode> = sqlx::query_as::<_, KgNode>(
            r#"
            SELECT * FROM kg_nodes
            WHERE focus_id = $1 AND node_type = $2
            ORDER BY created_at ASC
            "#,
        )
        .bind(focus_id)
        .bind(node_type)
        .fetch_all(pool)
        .await?;

        if !existing_nodes.is_empty() {
            let existing_labels: Vec<&str> =
                existing_nodes.iter().map(|n| n.label.as_str()).collect();

            if let Some(label_match) = find_matching_label(label, &existing_labels, config) {
                let matched_node = &existing_nodes[label_match.matched_index];
                let match_kind = match &label_match.kind {
                    LabelMatchKind::Exact => "exact".to_string(),
                    LabelMatchKind::Substring => "substring".to_string(),
                    LabelMatchKind::Fuzzy { similarity } => format!("fuzzy({similarity:.3})"),
                };

                // If the new confidence is higher, update the existing node
                if confidence_score > matched_node.confidence_score {
                    let updated = update_node(
                        pool,
                        focus_id,
                        &matched_node.id,
                        None,                        // don't change label
                        None,                        // don't change display_name
                        Some(confidence_score),      // bump confidence
                        Some(confidence_level),
                        None,                        // don't change metadata
                    )
                    .await?
                    .unwrap_or_else(|| matched_node.clone());

                    tracing::info!(
                        focus_id = focus_id,
                        new_label = label,
                        matched_label = matched_node.label,
                        match_kind = match_kind,
                        "KG node dedup: merged into existing node (confidence updated)"
                    );

                    return Ok(CreateNodeOutcome::Merged {
                        node: updated,
                        match_kind,
                    });
                }

                tracing::info!(
                    focus_id = focus_id,
                    new_label = label,
                    matched_label = matched_node.label,
                    match_kind = match_kind,
                    "KG node dedup: merged into existing node (kept existing confidence)"
                );

                return Ok(CreateNodeOutcome::Merged {
                    node: matched_node.clone(),
                    match_kind,
                });
            }
        }
    }

    // No match found (or dedup disabled) — create new node
    let node = create_node(
        pool,
        focus_id,
        label,
        node_type,
        display_name,
        confidence_score,
        confidence_level,
        provenance_type,
        provenance_id,
        metadata,
    )
    .await?;

    Ok(CreateNodeOutcome::Created(node))
}

// ── Edges ──

/// Create a new KG edge between two nodes.
#[allow(clippy::too_many_arguments)]
pub async fn create_edge(
    pool: &PgPool,
    focus_id: &str,
    from_node_id: &str,
    to_node_id: &str,
    relationship_type: &str,
    label: Option<&str>,
    confidence_score: f32,
    provenance_type: &str,
    provenance_id: Option<&str>,
) -> Result<KgEdge, sqlx::Error> {
    let id = generate_edge_id();
    sqlx::query_as::<_, KgEdge>(
        r#"
        INSERT INTO kg_edges (
            id, focus_id, from_node_id, to_node_id,
            relationship_type, label,
            confidence_score, provenance_type, provenance_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING *
        "#,
    )
    .bind(&id)
    .bind(focus_id)
    .bind(from_node_id)
    .bind(to_node_id)
    .bind(relationship_type)
    .bind(label)
    .bind(confidence_score)
    .bind(provenance_type)
    .bind(provenance_id)
    .fetch_one(pool)
    .await
}

/// List KG edges for a focus.
pub async fn list_edges(
    pool: &PgPool,
    focus_id: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<KgEdge>, sqlx::Error> {
    sqlx::query_as::<_, KgEdge>(
        r#"
        SELECT * FROM kg_edges
        WHERE focus_id = $1
        ORDER BY created_at DESC
        LIMIT $2 OFFSET $3
        "#,
    )
    .bind(focus_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pool)
    .await
}

/// Delete a KG edge. Returns true if deleted.
pub async fn delete_edge(
    pool: &PgPool,
    focus_id: &str,
    edge_id: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM kg_edges WHERE id = $1 AND focus_id = $2")
        .bind(edge_id)
        .bind(focus_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}
