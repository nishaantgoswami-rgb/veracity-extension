//! Workspace routes: /api/workspaces/*

use axum::{
    extract::{Path, State},
    routing::{delete, get},
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_service::types::Workspace;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/workspaces", get(get_workspaces).post(create_workspace))
        .route("/workspaces/:id", delete(delete_workspace).put(update_workspace))
}

async fn get_workspaces(
    State(state): State<AppState>,
) -> RouteResult<Vec<Workspace>> {
    veracity_service::workspace::get_workspaces(&state.service, None)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct CreateWorkspaceBody {
    name: String,
    description: Option<String>,
}

async fn create_workspace(
    State(state): State<AppState>,
    Json(body): Json<CreateWorkspaceBody>,
) -> RouteResult<Workspace> {
    veracity_service::workspace::create_workspace(
        &state.service,
        body.name,
        body.description,
        None,
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn delete_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<bool> {
    veracity_service::workspace::delete_workspace(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct UpdateWorkspaceBody {
    name: String,
    description: Option<String>,
}

async fn update_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateWorkspaceBody>,
) -> RouteResult<Workspace> {
    veracity_service::workspace::update_workspace(
        &state.service,
        &id,
        body.name,
        body.description,
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}
