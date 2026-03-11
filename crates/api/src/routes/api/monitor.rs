//! Monitor routes: /api/monitor/*

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use super::{RouteError, RouteResult};
use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/monitor/count", get(get_unacknowledged_count))
        .route(
            "/monitor/updates/{workspace_id}",
            get(get_workspace_updates),
        )
        .route(
            "/monitor/updates/{workspace_id}/acknowledge",
            post(acknowledge_all_updates),
        )
        .route("/monitor/updates/{id}/ack", post(acknowledge_update))
        .route("/monitor/toggle/{workspace_id}", post(toggle_monitoring))
}

async fn get_unacknowledged_count(State(state): State<AppState>) -> RouteResult<usize> {
    veracity_service::monitor::count_unacknowledged(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct UpdatesQuery {
    include_acknowledged: Option<bool>,
}

async fn get_workspace_updates(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    Query(q): Query<UpdatesQuery>,
) -> RouteResult<Vec<veracity_service::monitor::MonitorUpdate>> {
    veracity_service::monitor::get_updates(
        &state.service,
        &workspace_id,
        q.include_acknowledged.unwrap_or(false),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn acknowledge_update(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<bool> {
    veracity_service::monitor::acknowledge_update(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn acknowledge_all_updates(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> RouteResult<usize> {
    veracity_service::monitor::acknowledge_all(&state.service, &workspace_id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct ToggleBody {
    enabled: bool,
}

async fn toggle_monitoring(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    Json(body): Json<ToggleBody>,
) -> RouteResult<bool> {
    veracity_service::monitor::toggle_monitoring(&state.service, &workspace_id, body.enabled)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
