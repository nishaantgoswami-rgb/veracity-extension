//! Provenance routes: /api/provenance/*

use axum::{
    routing::post,
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_service::types::EvidenceChainInfo;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/provenance/trace", post(trace_provenance))
        .route("/provenance/score", post(quick_provenance_score))
}

#[derive(Deserialize)]
struct TraceProvenanceBody {
    article_url: String,
    article_title: String,
    links: Vec<String>,
    claim: Option<String>,
}

async fn trace_provenance(
    Json(body): Json<TraceProvenanceBody>,
) -> RouteResult<EvidenceChainInfo> {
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

async fn quick_provenance_score(
    Json(body): Json<QuickScoreBody>,
) -> RouteResult<u8> {
    veracity_service::provenance::quick_provenance_score(&body.article_url, &body.links)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
