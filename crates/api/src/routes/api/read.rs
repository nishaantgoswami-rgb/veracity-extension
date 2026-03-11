//! Read state routes: /api/read/*

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use uuid::Uuid;

use super::{RouteError, RouteResult};
use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/read", get(get_read_article_ids))
        .route("/read/clear", post(clear_read_history))
        .route(
            "/read/{article_id}",
            post(mark_article_read).delete(mark_article_unread),
        )
}

async fn get_read_article_ids(State(state): State<AppState>) -> RouteResult<Vec<String>> {
    let ids =
        veracity_service::read_state::get_read_article_ids(state.service.read_state.as_ref(), None)
            .await
            .map_err(RouteError::from)?;

    Ok(Json(ids.into_iter().map(|id| id.to_string()).collect()))
}

async fn clear_read_history(State(state): State<AppState>) -> RouteResult<usize> {
    veracity_service::read_state::clear_read_history(state.service.read_state.as_ref(), None)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn mark_article_read(
    State(state): State<AppState>,
    Path(article_id): Path<String>,
) -> RouteResult<bool> {
    let uuid = Uuid::parse_str(&article_id).map_err(|e| {
        RouteError(
            axum::http::StatusCode::BAD_REQUEST,
            format!("Invalid article ID: {}", e),
        )
    })?;

    veracity_service::read_state::mark_article_read(state.service.read_state.as_ref(), uuid, None)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn mark_article_unread(
    State(state): State<AppState>,
    Path(article_id): Path<String>,
) -> RouteResult<bool> {
    let uuid = Uuid::parse_str(&article_id).map_err(|e| {
        RouteError(
            axum::http::StatusCode::BAD_REQUEST,
            format!("Invalid article ID: {}", e),
        )
    })?;

    veracity_service::read_state::mark_article_unread(state.service.read_state.as_ref(), uuid, None)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
