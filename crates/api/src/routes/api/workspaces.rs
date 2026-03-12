//! Workspace routes: /api/workspaces/*

use axum::{
    extract::{Path, State},
    routing::get,
    Json, Router,
};
use serde::Deserialize;

use super::{RouteError, RouteResult};
use crate::auth::AuthUser;
use crate::AppState;
use veracity_service::types::{Workspace, WorkspaceDetail, WorkspaceNoteInfo, WorkspaceSourceInfo};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/workspaces", get(get_workspaces).post(create_workspace))
        .route(
            "/workspaces/{id}",
            get(get_workspace_detail)
                .delete(delete_workspace)
                .put(update_workspace),
        )
        .route(
            "/workspaces/{id}/sources",
            get(get_workspace_sources).post(add_workspace_source),
        )
        .route(
            "/workspaces/{id}/notes",
            get(get_workspace_notes).post(add_workspace_note),
        )
}

async fn get_workspaces(
    State(state): State<AppState>,
    user: AuthUser,
) -> RouteResult<Vec<Workspace>> {
    veracity_service::workspace::get_workspaces(&state.service, Some(user.id))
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
    user: AuthUser,
    Json(body): Json<CreateWorkspaceBody>,
) -> RouteResult<Workspace> {
    veracity_service::workspace::create_workspace(
        &state.service,
        body.name,
        body.description,
        Some(user.id),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn get_workspace_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<WorkspaceDetail> {
    veracity_service::workspace::get_workspace_detail(&state.service, &id)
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
    veracity_service::workspace::update_workspace(&state.service, &id, body.name, body.description)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct AddSourceBody {
    url: String,
    title: Option<String>,
    source_type: Option<String>,
}

async fn add_workspace_source(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AddSourceBody>,
) -> RouteResult<WorkspaceSourceInfo> {
    veracity_service::workspace::add_workspace_source(
        &state.service,
        &id,
        &body.url,
        body.title.as_deref(),
        body.source_type.as_deref(),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn get_workspace_sources(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<Vec<WorkspaceSourceInfo>> {
    veracity_service::workspace::get_workspace_sources(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct AddNoteBody {
    content: String,
    note_type: Option<String>,
}

async fn add_workspace_note(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AddNoteBody>,
) -> RouteResult<WorkspaceNoteInfo> {
    veracity_service::workspace::add_workspace_note(
        &state.service,
        &id,
        &body.content,
        body.note_type.as_deref(),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn get_workspace_notes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<Vec<WorkspaceNoteInfo>> {
    veracity_service::workspace::get_workspace_notes(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
