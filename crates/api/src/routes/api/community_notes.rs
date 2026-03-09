//! Community notes routes: /api/community-notes/*

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_service::types::CommunityNoteMatchInfo;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/community-notes/find", post(find_community_notes))
        .route("/community-notes/count", get(get_community_notes_count))
}

#[derive(Deserialize)]
struct FindNotesBody {
    url: String,
}

async fn find_community_notes(
    State(state): State<AppState>,
    Json(body): Json<FindNotesBody>,
) -> RouteResult<CommunityNoteMatchInfo> {
    veracity_service::community::find_community_notes(&state.service, &body.url)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn get_community_notes_count(
    State(state): State<AppState>,
) -> RouteResult<usize> {
    veracity_service::community::get_community_notes_count(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
