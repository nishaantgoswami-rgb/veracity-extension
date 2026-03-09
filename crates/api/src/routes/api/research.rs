//! Research routes: /api/research/*

use axum::{
    extract::State,
    routing::post,
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_service::types::{ResearchQueryInput, ResearchResult};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/research/query", post(research_query))
        .route("/research/deep", post(deep_research))
}

async fn research_query(
    State(state): State<AppState>,
    Json(input): Json<ResearchQueryInput>,
) -> RouteResult<ResearchResult> {
    veracity_service::research::research_query(&state.service, input)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct DeepResearchBody {
    query: String,
    max_depth: Option<u8>,
}

async fn deep_research(
    State(state): State<AppState>,
    Json(body): Json<DeepResearchBody>,
) -> RouteResult<ResearchResult> {
    veracity_service::research::deep_research(&state.service, &body.query, body.max_depth)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
