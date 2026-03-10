//! Topic routes: /api/topics/*

use axum::{
    extract::{Path, State},
    routing::{delete, get},
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_service::types::Topic;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/topics", get(get_topics).post(follow_topic))
        .route("/topics/{id}", delete(unfollow_topic))
}

async fn get_topics(
    State(state): State<AppState>,
) -> RouteResult<Vec<Topic>> {
    veracity_service::topic::get_topics(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct FollowTopicBody {
    name: String,
    query: Option<String>,
    description: Option<String>,
}

async fn follow_topic(
    State(state): State<AppState>,
    Json(body): Json<FollowTopicBody>,
) -> RouteResult<Topic> {
    veracity_service::topic::follow_topic(
        &state.service,
        &body.name,
        body.query.as_deref(),
        body.description.as_deref(),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn unfollow_topic(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<bool> {
    veracity_service::topic::unfollow_topic(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
