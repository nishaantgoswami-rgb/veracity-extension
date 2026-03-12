//! HTTP write handlers for extended Research Graph endpoints.
//!
//! Covers routes not in `rg_write.rs`:
//! - `POST /research/{workspace_id}/questions/{question_id}/decompose`
//! - `DELETE /research/{workspace_id}/theories/{theory_id}/evidence/{evidence_id}`
//! - `POST /research/{workspace_id}/reasoning`
//! - `POST /research/{workspace_id}/reasoning/{step_id}/chain`
//! - `POST /research/{workspace_id}/workspace-anchor`
//!
//! All handlers:
//! 1. Validate workspace ownership via PostgreSQL.
//! 2. Extract `Arc<QueryRouter>` — return HTTP 503 if unavailable.
//! 3. Call the appropriate `typedb_write::*` function under a 5s timeout.
//! 4. Synchronously invalidate affected cache keys before responding.
//! 5. Publish a `GraphEvent` to the Redis pub/sub channel (fire-and-forget).
//! 6. Return the appropriate HTTP status and body.

use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, post},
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

/// Build the router for extended Research Graph write endpoints.
pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/research/{workspace_id}/questions/{question_id}/decompose",
            post(decompose_question),
        )
        .route(
            "/research/{workspace_id}/theories/{theory_id}/evidence/{evidence_id}",
            delete(unlink_evidence),
        )
        .route(
            "/research/{workspace_id}/reasoning",
            post(create_reasoning_step),
        )
        .route(
            "/research/{workspace_id}/reasoning/{step_id}/chain",
            post(chain_reasoning_step),
        )
        .route(
            "/research/{workspace_id}/workspace-anchor",
            post(create_workspace_anchor),
        )
}

// ── Request body types ────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct DecomposeQuestionBody {
    question_text: String,
}

#[derive(Deserialize)]
struct CreateReasoningStepBody {
    step_text: String,
    step_order: u32,
    anchor_id: String,
    anchor_type: String,
}

#[derive(Deserialize)]
struct ChainStepBody {
    next_step_id: String,
}

#[derive(Deserialize)]
struct CreateWorkspaceAnchorBody {
    anchor_question_text: String,
}

// ── Handlers ──────────────────────────────────────────────────────────────────

/// `POST /api/research/{workspace_id}/questions/{question_id}/decompose`
///
/// Creates a new sub-question under the given parent question.
async fn decompose_question(
    State(state): State<AppState>,
    Path((workspace_id, question_id)): Path<(String, String)>,
    auth: AuthUser,
    Json(body): Json<DecomposeQuestionBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    if body.question_text.is_empty() || body.question_text.len() > 10_000 {
        return Err(RouteError(
            StatusCode::BAD_REQUEST,
            "question_text must be 1-10000 chars".to_string(),
        ));
    }

    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let child_id = tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::create_research_question(
            &qr.typedb,
            &workspace_id,
            &user_id,
            &body.question_text,
            Some(&question_id),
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

    // Invalidate questions cache.
    let cache_key = format!("qr:questions:{}:{}", workspace_id, user_id);
    qr.cache.del(&cache_key).await.ok();

    // Publish graph event (no QuestionUpdated variant exists; use GraphSync).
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
        Json(serde_json::json!({ "question_id": child_id })),
    ))
}

/// `DELETE /api/research/{workspace_id}/theories/{theory_id}/evidence/{evidence_id}`
///
/// Removes the evidence link between a theory and an evidence entity.
async fn unlink_evidence(
    State(state): State<AppState>,
    Path((workspace_id, theory_id, evidence_id)): Path<(String, String, String)>,
    auth: AuthUser,
) -> Result<StatusCode, RouteError> {
    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::unlink_theory_from_evidence(
            &qr.typedb,
            &theory_id,
            &evidence_id,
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

    // Invalidate theory-evidence-link and theories caches.
    let tel_key = format!("qr:tel:{}:{}", theory_id, user_id);
    let theories_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&tel_key).await.ok();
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

    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/research/{workspace_id}/reasoning`
///
/// Creates a reasoning step anchored to a theory or research question.
async fn create_reasoning_step(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
    Json(body): Json<CreateReasoningStepBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    if body.step_text.is_empty() || body.step_text.len() > 10_000 {
        return Err(RouteError(
            StatusCode::BAD_REQUEST,
            "step_text must be 1-10000 chars".to_string(),
        ));
    }
    if body.step_order < 1 {
        return Err(RouteError(
            StatusCode::BAD_REQUEST,
            "step_order must be >= 1".to_string(),
        ));
    }
    if body.anchor_type != "working-theory" && body.anchor_type != "research-question" {
        return Err(RouteError(
            StatusCode::BAD_REQUEST,
            "anchor_type must be 'working-theory' or 'research-question'".to_string(),
        ));
    }
    if body.anchor_id.is_empty() {
        return Err(RouteError(
            StatusCode::BAD_REQUEST,
            "anchor_id must not be empty".to_string(),
        ));
    }

    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let step_id = tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::add_reasoning_step_anchored(
            &qr.typedb,
            &workspace_id,
            &user_id,
            &body.step_text,
            body.step_order,
            &body.anchor_id,
            &body.anchor_type,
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

    // Invalidate theories cache (reasoning steps affect theory/question state).
    let cache_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&cache_key).await.ok();

    // Publish graph event.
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
        Json(serde_json::json!({ "step_id": step_id })),
    ))
}

/// `POST /api/research/{workspace_id}/reasoning/{step_id}/chain`
///
/// Links two reasoning steps in sequence via a `reasoning-chain` relation.
async fn chain_reasoning_step(
    State(state): State<AppState>,
    Path((workspace_id, step_id)): Path<(String, String)>,
    auth: AuthUser,
    Json(body): Json<ChainStepBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    if body.next_step_id.is_empty() {
        return Err(RouteError(
            StatusCode::BAD_REQUEST,
            "next_step_id must not be empty".to_string(),
        ));
    }

    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::chain_reasoning_step(
            &qr.typedb,
            &step_id,
            &body.next_step_id,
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
    let cache_key = format!("qr:theories:{}:{}", workspace_id, user_id);
    qr.cache.del(&cache_key).await.ok();

    // Publish graph event.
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
        Json(serde_json::json!({
            "prior_step_id": step_id,
            "next_step_id": body.next_step_id,
        })),
    ))
}

/// `POST /api/research/{workspace_id}/workspace-anchor`
///
/// Creates the workspace anchor node in TypeDB and links it to a new root question.
/// Call once when a workspace is first used with the Research Graph.
async fn create_workspace_anchor(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
    Json(body): Json<CreateWorkspaceAnchorBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), RouteError> {
    if body.anchor_question_text.is_empty() || body.anchor_question_text.len() > 10_000 {
        return Err(RouteError(
            StatusCode::BAD_REQUEST,
            "anchor_question_text must be 1-10000 chars".to_string(),
        ));
    }

    let qr = extract_qr(&state)?;
    let user_id = auth.id.to_string();
    validate_workspace(&qr.pg, &workspace_id, &user_id).await?;

    let anchor_question_id = tokio::time::timeout(
        Duration::from_millis(qr.config().typedb_write_timeout_ms),
        typedb_write::create_workspace_anchor(
            &qr.typedb,
            &workspace_id,
            &user_id,
            &body.anchor_question_text,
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

    // Invalidate questions cache.
    let cache_key = format!("qr:questions:{}:{}", workspace_id, user_id);
    qr.cache.del(&cache_key).await.ok();

    // Publish graph event.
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
        Json(serde_json::json!({
            "workspace_id": workspace_id,
            "anchor_question_id": anchor_question_id,
        })),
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
