//! HTTP read handlers for `/api/graph/*` routes.
//!
//! Each handler translates HTTP path/query parameters into a `QueryRequest` variant,
//! dispatches through the query router, and returns a JSON-wrapped `ApiEnvelope`.
//! All handlers require a valid JWT and extract `AuthUser`.

use std::sync::Arc;
use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use super::RouteError;
use crate::auth::AuthUser;
use crate::query_router::{
    self, events,
    types::{ApiEnvelope, InferenceJob, InferencePattern, JobStatus, QueryRequest},
};
use crate::AppState;

/// Build the router for all `/api/graph/*` read and SSE endpoints.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/graph/entities/{entity_id}", get(get_entity))
        .route(
            "/graph/entities/{entity_id}/relationships",
            get(get_entity_relationships),
        )
        .route(
            "/graph/workspaces/{workspace_id}/evidence",
            get(get_workspace_evidence),
        )
        .route(
            "/graph/workspaces/{workspace_id}/theories",
            get(get_workspace_theories),
        )
        .route(
            "/graph/workspaces/{workspace_id}",
            get(get_workspace_detail),
        )
        .route(
            "/graph/theories/{theory_id}/evidence",
            get(get_theory_evidence_links),
        )
        .route(
            "/graph/entities/{entity_id}/lifecycle",
            get(get_evidence_lifecycle),
        )
        .route(
            "/graph/documents/{document_id}/citations",
            get(get_citation_graph),
        )
        .route(
            "/graph/theories/{theory_id}/relationships",
            get(get_theory_relationships),
        )
        .route("/graph/inference/request", post(request_inference_job))
        .route("/graph/inference/{job_id}", get(get_inference_job))
        .route("/graph/events", get(events::graph_events_sse))
        .route(
            "/graph/snapshot/{workspace_id}",
            get(events::graph_snapshot),
        )
}

// ── Read handlers ─────────────────────────────────────────────────────────────

async fn get_entity(
    State(state): State<AppState>,
    Path(entity_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::EntityLookup {
        entity_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

async fn get_entity_relationships(
    State(state): State<AppState>,
    Path(entity_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::DirectRelationships {
        entity_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

async fn get_workspace_evidence(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::WorkspaceEvidence {
        workspace_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

async fn get_workspace_theories(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::WorkingTheories {
        workspace_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

async fn get_workspace_detail(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::WorkspaceDetail {
        workspace_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

async fn get_theory_evidence_links(
    State(state): State<AppState>,
    Path(theory_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::TheoryEvidenceLinks {
        theory_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

async fn get_evidence_lifecycle(
    State(state): State<AppState>,
    Path(entity_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::EvidenceLifecycle {
        entity_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

#[derive(Deserialize)]
struct CitationGraphParams {
    depth: Option<u8>,
}

async fn get_citation_graph(
    State(state): State<AppState>,
    Path(document_id): Path<String>,
    Query(params): Query<CitationGraphParams>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::CitationGraph {
        document_id,
        depth: params.depth.unwrap_or(2),
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

async fn get_theory_relationships(
    State(state): State<AppState>,
    Path(theory_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, RouteError> {
    let qr = extract_qr(&state)?;
    qr.dispatch(QueryRequest::TheoryRelationships {
        theory_id,
        user_id: auth.id.to_string(),
    })
    .await
    .map(Json)
    .map_err(|e| RouteError(e.http_status(), e.to_string()))
}

// ── Inference job handlers ────────────────────────────────────────────────────

#[derive(Deserialize)]
struct InferenceJobRequest {
    pattern: InferencePattern,
    scope_hash: Option<String>,
}

/// `POST /api/graph/inference/request` — enqueue a background inference job.
///
/// Returns HTTP 202 Accepted with `{ "job_id": "..." }`. The job runs
/// asynchronously; poll `GET /api/graph/inference/{job_id}` for status.
async fn request_inference_job(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<InferenceJobRequest>,
) -> Result<impl IntoResponse, RouteError> {
    let qr = extract_qr(&state)?;

    let job_id = uuid::Uuid::new_v4().to_string();
    let scope_hash = body.scope_hash.clone().unwrap_or_default();
    let user_id = auth.id.to_string();

    let job = InferenceJob {
        job_id: job_id.clone(),
        pattern: body.pattern.clone(),
        user_id: user_id.clone(),
        scope_hash: scope_hash.clone(),
        status: JobStatus::Pending,
        created_at: chrono::Utc::now(),
        completed_at: None,
        result: None,
        error: None,
    };

    let job_key = format!("qr:job:{}", job_id);
    qr.cache.set(&job_key, &job, 3_600).await.ok();

    // Clone the Arc so the background task owns it.
    let qr_owned: Arc<query_router::QueryRouter> = qr.clone();
    let job_id_bg = job_id.clone();
    let pattern = body.pattern.clone();

    tokio::spawn(async move {
        // Mark as running.
        let running = InferenceJob {
            job_id: job_id_bg.clone(),
            pattern: pattern.clone(),
            user_id: user_id.clone(),
            scope_hash: scope_hash.clone(),
            status: JobStatus::Running,
            created_at: chrono::Utc::now(),
            completed_at: None,
            result: None,
            error: None,
        };
        let k = format!("qr:job:{}", job_id_bg);
        qr_owned.cache.set(&k, &running, 3_600).await.ok();

        let req = QueryRequest::InferencePattern {
            pattern: pattern.clone(),
            user_id: user_id.clone(),
            scope_hash: scope_hash.clone(),
        };

        let (status, result, error) = match tokio::time::timeout(
            Duration::from_millis(qr_owned.config().typedb_read_timeout_ms),
            qr_owned.dispatch(req),
        )
        .await
        {
            Ok(Ok(env)) => (JobStatus::Completed, Some(env.data), None),
            Ok(Err(e)) => (JobStatus::Failed, None, Some(e.to_string())),
            Err(_) => (
                JobStatus::Failed,
                None,
                Some("Inference timeout".to_string()),
            ),
        };

        let is_completed = matches!(status, JobStatus::Completed);
        let completed = InferenceJob {
            job_id: job_id_bg.clone(),
            pattern: pattern.clone(),
            user_id: user_id.clone(),
            scope_hash: scope_hash.clone(),
            status,
            created_at: chrono::Utc::now(),
            completed_at: Some(chrono::Utc::now()),
            result,
            error,
        };
        qr_owned.cache.set(&k, &completed, 3_600).await.ok();

        // Publish completion event.
        let pattern_str = serde_json::to_string(&pattern).unwrap_or_else(|_| "unknown".into());
        let evt = events::GraphEvent::InferenceComplete {
            job_id: job_id_bg,
            pattern: pattern_str,
            status: if is_completed { "success" } else { "error" }.to_string(),
            at: chrono::Utc::now(),
        };
        events::publish_graph_event(&qr_owned.cache, &user_id, "", &evt)
            .await
            .ok();
    });

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({ "job_id": job_id })),
    ))
}

/// `GET /api/graph/inference/{job_id}` — retrieve inference job status.
async fn get_inference_job(
    State(state): State<AppState>,
    Path(job_id): Path<String>,
    auth: AuthUser,
) -> Result<Json<InferenceJob>, RouteError> {
    let qr = extract_qr(&state)?;
    let job_key = format!("qr:job:{}", job_id);

    let job: InferenceJob =
        qr.cache.get(&job_key).await.ok_or_else(|| {
            RouteError(StatusCode::NOT_FOUND, "Inference job not found".to_string())
        })?;

    // Ensure the job belongs to the requesting user.
    if job.user_id != auth.id.to_string() {
        return Err(RouteError(
            StatusCode::FORBIDDEN,
            "Access denied".to_string(),
        ));
    }

    Ok(Json(job))
}

// ── Helper ────────────────────────────────────────────────────────────────────

/// Extract `Arc<QueryRouter>` from `AppState`, returning 503 if unavailable.
fn extract_qr(state: &AppState) -> Result<&Arc<query_router::QueryRouter>, RouteError> {
    state.query_router.as_ref().ok_or_else(|| {
        RouteError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Query router unavailable — TypeDB not connected".to_string(),
        )
    })
}
