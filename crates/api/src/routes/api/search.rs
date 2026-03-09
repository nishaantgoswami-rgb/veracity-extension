//! Search routes: /api/search*

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_service::types::{WebSearchResultInfo, SourceDiscoveryResult};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/search", get(search_web))
        .route("/search/discover", post(search_and_discover))
        // Narrative label endpoint
        .route("/narrative/label", post(generate_narrative_label))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

async fn search_web(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> RouteResult<Vec<WebSearchResultInfo>> {
    veracity_service::discovery::search_web(&state.service, &q.q)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct SearchDiscoverBody {
    query: String,
    include_web_search: Option<bool>,
}

async fn search_and_discover(
    State(state): State<AppState>,
    Json(body): Json<SearchDiscoverBody>,
) -> RouteResult<SourceDiscoveryResult> {
    let include_web_search = body.include_web_search.unwrap_or(true);
    veracity_service::discovery::search_and_discover(
        &state.service,
        &body.query,
        include_web_search,
        None,
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct NarrativeLabelBody {
    #[allow(dead_code)]
    titles: Vec<String>,
}

/// Generate a heuristic narrative label from article titles.
/// Currently returns a stub; the full implementation requires LLM support.
async fn generate_narrative_label(
    Json(body): Json<NarrativeLabelBody>,
) -> RouteResult<String> {
    // Use the first title as a simple heuristic label
    let label = body.titles.first()
        .map(|t| t.chars().take(60).collect::<String>())
        .unwrap_or_else(|| "Untitled Narrative".to_string());
    Ok(Json(label))
}
