//! Provenance routes: /api/provenance/*

use axum::{extract::State, routing::post, Json, Router};
use serde::Deserialize;

use super::{RouteError, RouteResult};
use crate::{auth::AuthUser, AppState};
use veracity_service::types::EvidenceChainInfo;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/provenance/trace", post(trace_provenance))
        .route("/provenance/score", post(quick_provenance_score))
        .route("/provenance/dag/trace", post(trace_dag))
}

#[derive(Deserialize)]
struct TraceProvenanceBody {
    article_url: String,
    article_title: String,
    links: Vec<String>,
    claim: Option<String>,
}

async fn trace_provenance(Json(body): Json<TraceProvenanceBody>) -> RouteResult<EvidenceChainInfo> {
    veracity_service::provenance::trace_provenance(
        &body.article_url,
        &body.article_title,
        &body.links,
        body.claim.as_deref(),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct QuickScoreBody {
    article_url: String,
    links: Vec<String>,
}

async fn quick_provenance_score(Json(body): Json<QuickScoreBody>) -> RouteResult<u8> {
    veracity_service::provenance::quick_provenance_score(&body.article_url, &body.links)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct DagTraceBody {
    investigation_id: String,
    claim_id: String,
    claim_text: String,
    source_urls: Vec<String>,
    #[serde(default = "default_max_depth")]
    max_depth: u8,
    #[serde(default = "default_max_fetches")]
    max_fetches: u8,
}

fn default_max_depth() -> u8 {
    4
}

fn default_max_fetches() -> u8 {
    20
}

async fn trace_dag(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<DagTraceBody>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/provenance/trace",
        engine_url, body.investigation_id
    );

    let payload = serde_json::json!({
        "claim_id": body.claim_id,
        "claim_text": body.claim_text,
        "source_urls": body.source_urls,
        "max_depth": body.max_depth,
        "max_fetches": body.max_fetches,
    });

    let response = state
        .investigation_client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("X-User-Id", &user_id)
        .json(&payload)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to reach investigation engine for DAG trace");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to reach investigation engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error on DAG trace");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse DAG trace response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}
