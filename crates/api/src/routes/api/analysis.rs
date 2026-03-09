//! Analysis routes: /api/analysis/*

use axum::{
    extract::State,
    routing::post,
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_service::types::ArticleAnalysisResult;
use veracity_core::ExtractedFact;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/analysis/defluff", post(defluff_article))
        .route("/analysis/emotional-score", post(quick_emotional_score))
        .route("/analysis/facts", post(extract_facts))
}

#[derive(Deserialize)]
struct DefluffBody {
    url: Option<String>,
    text: String,
}

async fn defluff_article(
    State(state): State<AppState>,
    Json(body): Json<DefluffBody>,
) -> RouteResult<ArticleAnalysisResult> {
    veracity_service::analysis::defluff_article(
        &state.service,
        body.url.as_deref(),
        &body.text,
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct TextBody {
    text: String,
}

async fn quick_emotional_score(
    State(state): State<AppState>,
    Json(body): Json<TextBody>,
) -> RouteResult<f32> {
    veracity_service::analysis::quick_emotional_score(&state.service, &body.text)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn extract_facts(
    Json(body): Json<TextBody>,
) -> RouteResult<Vec<ExtractedFact>> {
    veracity_service::analysis::extract_facts(&body.text)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
