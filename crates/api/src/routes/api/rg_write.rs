//! HTTP write handlers for `/api/research/{workspace_id}/*` routes.
//!
//! Each handler:
//! 1. Validates workspace ownership via PostgreSQL.
//! 2. Extracts `Arc<QueryRouter>` — returns HTTP 503 if unavailable.
//! 3. Calls the appropriate `typedb_write::*` function under a timeout.
//! 4. Synchronously invalidates affected cache keys before responding.
//! 5. Publishes a `GraphEvent` to the Redis pub/sub channel.
//! 6. Returns HTTP 201 Created with the entity ID, or HTTP 200 for updates.

use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{patch, post},
    Json, Router,
};
use serde::Deserialize;

use super::RouteError;
use crate::auth::AuthUser;
use crate::query_router::{
    self, events,
    events::GraphEvent,
    pg_queries, typedb_write,
};
use crate::AppState;

/// Build the router for all `/api/research/{workspace_id}/*` write endpoints.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/research/{workspace_id}/questions",
            post(create_question),
        )
        .route(
            "/research/{workspace_id}/theories",
            post(create_theory),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}",
            patch(update_theory).delete(delete_theory),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}/evidence",
            post(link_theory_evidence),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}/questions/{question_id}",
            post(link_theory_question),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}/relationships",
            post(create_theory_relationship),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}/reasoning",
            post(add_reasoning_step),
        )
        .route(
            "/research/{workspace_id}/annotations",
            post(create_annotation),
        )
        .route(
            "/research/{workspace_id}/llm-interactions",
            post(record_llm_interaction),
        )
}

// ── Request body types ────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct CreateQuestionBody {
    question_text: String,
    parent_question_id: Option<String>,
}

#[derive(Deserialize)]
struct CreateTheoryBody {
    theory_text: String,
}

#[derive(Deserialize)]
struct UpdateTheoryBody {
    theory_text: Option<String>,
    status: Option<String>,
}

#[derive(Deserialize)]
struct LinkTheoryEvidenceBody {
    evidence_id: String,
    qualification: String,
}

#[derive(Deserialize)]
struct CreateTheoryRelationshipBody {
    related_theory_id: String,
    relationship_type: String,
}

#[derive(Deserialize)]
struct AddReasoningStepBody {
    step_text: String,
    chain_position: i64,
}

#[derive(Deserialize)]
struct CreateAnnotationBody {
    target_id: String,
    target_type: String,
    annotation_text: String,
}

#[derive(Deserialize)]
struct RecordLlmInteractionBody {
    produced_theory_ids: Vec<String>,
    produced_question_ids: Vec<String>,
}

// ── Handlers ──────────────────────────────────────────────────────────────────

/// `POST /api/research/{workspace_id}/questions`
async fn create_question(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
    Json(body): Json<CreateQuestionBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let question_id = tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::create_research_question(
            &qr.typedb,
            &workspace_id,
            &user_id,
            &body.question_text,
            body.parent_question_id.as_deref(),
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Publish graph event (no theory-specific event type; use GraphSync to signal change).
    let evt = GraphEvent::GraphSync {
        workspace_id: workspace_id.clone(),
        lag_ms: 0,
        pending_events: 0,
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "question_id": question_id })),
    ))
}

/// `POST /api/research/{workspace_id}/theories`
async fn create_theory(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
    Json(body): Json<CreateTheoryBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let theory_id = tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::create_working_theory(
            &qr.typedb,
            &workspace_id,
            &user_id,
            &body.theory_text,
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate theories cache for this workspace.
    let cache_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&cache_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::TheoryUpdated {
        workspace_id: workspace_id.clone(),
        theory_id: theory_id.clone(),
        change: "created".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "theory_id": theory_id })),
    ))
}

/// `PATCH /api/research/{workspace_id}/theories/{theory_id}`
async fn update_theory(
    State(state): State<AppState>,
    Path((workspace_id, theory_id)): Path<(String, String)>,
    auth: AuthUser,
    Json(body): Json<UpdateTheoryBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::update_working_theory(
            &qr.typedb,
            &theory_id,
            &user_id,
            body.theory_text.as_deref(),
            body.status.as_deref(),
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate theories cache.
    let cache_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&cache_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::TheoryUpdated {
        workspace_id: workspace_id.clone(),
        theory_id: theory_id.clone(),
        change: "updated".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((StatusCode::OK, Json(serde_json::json!({ "theory_id": theory_id }))))
}

/// `DELETE /api/research/{workspace_id}/theories/{theory_id}`
async fn delete_theory(
    State(state): State<AppState>,
    Path((workspace_id, theory_id)): Path<(String, String)>,
    auth: AuthUser,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::delete_working_theory(&qr.typedb, &theory_id, &user_id),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate theories cache and theory-evidence-link cache.
    let theories_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    let tel_key = format!("qr:tel:{}:{}", theory_id, user_id);
    qr.cache.del(&theories_key).await.ok();
    qr.cache.del(&tel_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::TheoryUpdated {
        workspace_id: workspace_id.clone(),
        theory_id: theory_id.clone(),
        change: "deleted".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((StatusCode::OK, Json(serde_json::json!({ "deleted": true }))))
}

/// `POST /api/research/{workspace_id}/theories/{theory_id}/evidence`
async fn link_theory_evidence(
    State(state): State<AppState>,
    Path((workspace_id, theory_id)): Path<(String, String)>,
    auth: AuthUser,
    Json(body): Json<LinkTheoryEvidenceBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::link_theory_to_evidence(
            &qr.typedb,
            &theory_id,
            &body.evidence_id,
            &user_id,
            &body.qualification,
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate theory-evidence-link and theories caches.
    let tel_key = format!("qr:tel:{}:{}", theory_id, user_id);
    let theories_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&tel_key).await.ok();
    qr.cache.del(&theories_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::EvidenceAdded {
        workspace_id: workspace_id.clone(),
        entity_id: body.evidence_id.clone(),
        entity_type: "evidence-entity".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "theory_id": theory_id })),
    ))
}

/// `POST /api/research/{workspace_id}/theories/{theory_id}/questions/{question_id}`
async fn link_theory_question(
    State(state): State<AppState>,
    Path((workspace_id, theory_id, question_id)): Path<(String, String, String)>,
    auth: AuthUser,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::link_theory_to_question(
            &qr.typedb,
            &theory_id,
            &question_id,
            &user_id,
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate theories cache.
    let theories_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&theories_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::TheoryUpdated {
        workspace_id: workspace_id.clone(),
        theory_id: theory_id.clone(),
        change: "updated".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "theory_id": theory_id })),
    ))
}

/// `POST /api/research/{workspace_id}/theories/{theory_id}/relationships`
async fn create_theory_relationship(
    State(state): State<AppState>,
    Path((workspace_id, theory_id)): Path<(String, String)>,
    auth: AuthUser,
    Json(body): Json<CreateTheoryRelationshipBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::create_theory_relationship(
            &qr.typedb,
            &theory_id,
            &body.related_theory_id,
            &user_id,
            &body.relationship_type,
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate theories cache.
    let theories_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&theories_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::TheoryUpdated {
        workspace_id: workspace_id.clone(),
        theory_id: theory_id.clone(),
        change: "updated".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "theory_id": theory_id })),
    ))
}

/// `POST /api/research/{workspace_id}/theories/{theory_id}/reasoning`
async fn add_reasoning_step(
    State(state): State<AppState>,
    Path((workspace_id, theory_id)): Path<(String, String)>,
    auth: AuthUser,
    Json(body): Json<AddReasoningStepBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let step_id = tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::add_reasoning_step(
            &qr.typedb,
            &workspace_id,
            &theory_id,
            &user_id,
            &body.step_text,
            body.chain_position,
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate theories cache.
    let theories_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&theories_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::TheoryUpdated {
        workspace_id: workspace_id.clone(),
        theory_id: theory_id.clone(),
        change: "updated".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "step_id": step_id })),
    ))
}

/// `POST /api/research/{workspace_id}/annotations`
async fn create_annotation(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
    Json(body): Json<CreateAnnotationBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let annotation_id = tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::create_annotation(
            &qr.typedb,
            &workspace_id,
            &user_id,
            &body.target_id,
            &body.target_type,
            &body.annotation_text,
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Invalidate entity cache for the annotation target.
    let entity_key = format!("qr:entity:{}:{}", user_id, body.target_id);
    qr.cache.del(&entity_key).await.ok();

    // Publish graph event.
    let evt = GraphEvent::EvidenceStateChanged {
        workspace_id: workspace_id.clone(),
        entity_id: body.target_id.clone(),
        from: "unannotated".to_string(),
        to: "annotated".to_string(),
        at: chrono::Utc::now(),
    };
    events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
        .await
        .ok();

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "annotation_id": annotation_id })),
    ))
}

/// `POST /api/research/{workspace_id}/llm-interactions`
async fn record_llm_interaction(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
    Json(body): Json<RecordLlmInteractionBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let interaction_id = uuid::Uuid::new_v4().to_string();

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::record_llm_interaction(
            &qr.typedb,
            &interaction_id,
            &workspace_id,
            &user_id,
            &body.produced_theory_ids,
            &body.produced_question_ids,
            &[],
        ),
    )
    .await
    .map_err(|_| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "TypeDB write timeout".to_string(),
        )
    })?
    .map_err(|e| RouteError(e.http_status(), e.to_string()))?;

    // Publish graph events for each produced theory.
    for theory_id in &body.produced_theory_ids {
        let evt = GraphEvent::TheoryUpdated {
            workspace_id: workspace_id.clone(),
            theory_id: theory_id.clone(),
            change: "created".to_string(),
            at: chrono::Utc::now(),
        };
        events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
            .await
            .ok();
    }
    // If no theories were produced, emit a GraphSync to signal the interaction was recorded.
    if body.produced_theory_ids.is_empty() {
        let evt = GraphEvent::GraphSync {
            workspace_id: workspace_id.clone(),
            lag_ms: 0,
            pending_events: 0,
        };
        events::publish_graph_event(&qr.cache, &user_id, &workspace_id, &evt)
            .await
            .ok();
    }

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "interaction_id": interaction_id })),
    ))
}

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Extract `Arc<QueryRouter>` from `AppState`, returning HTTP 503 if unavailable.
fn extract_qr(state: &AppState) -> Result<&Arc<query_router::QueryRouter>, RouteError> {
    state.query_router.as_ref().ok_or_else(|| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Query router unavailable — TypeDB not connected".to_string(),
        )
    })
}

/// Validate that `workspace_id` belongs to `user_id` via the query router's PG pool.
///
/// Returns HTTP 403 if the workspace is not found or does not belong to the user.
async fn validate_workspace(
    pg: &sqlx::PgPool,
    workspace_id: &str,
    user_id: &str,
) -> Result<(), RouteError> {
    pg_queries::fetch_workspace_meta(pg, workspace_id, user_id)
        .await
        .map(|_| ())
        .map_err(|_| {
            RouteError(
                StatusCode::FORBIDDEN,
                "Workspace not found or access denied".to_string(),
            )
        })
}
