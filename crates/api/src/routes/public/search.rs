//! Search routes.

use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use serde::Deserialize;

use crate::error::{ApiError, ApiResult};
use crate::search::SearchResponse;
use crate::AppState;

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/v1/search", get(search))
        .with_state(state)
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default = "default_limit")]
    limit: usize,
    #[serde(default)]
    category: Option<String>,
}

fn default_limit() -> usize {
    10
}

async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<SearchResponse>> {
    if query.q.is_empty() {
        return Err(ApiError::BadRequest("q parameter is required".to_string()));
    }

    if query.q.len() > 500 {
        return Err(ApiError::BadRequest(
            "Query too long (max 500 chars)".to_string(),
        ));
    }

    let limit = query.limit.min(50);

    tracing::debug!(
        query = %query.q,
        limit = limit,
        category = ?query.category,
        "Processing search request"
    );

    let response = match state
        .search
        .search(&query.q, limit, query.category.as_deref())
        .await
    {
        Ok(r) => r,
        Err(e) => {
            tracing::warn!(
                query = %query.q,
                error = %e,
                "SearXNG unavailable — returning empty results"
            );
            SearchResponse {
                query: query.q.clone(),
                results: vec![],
                count: 0,
                cached: false,
            }
        }
    };

    Ok(Json(response))
}
