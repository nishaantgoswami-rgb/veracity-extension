//! Workspace routes: /api/workspaces/*

use axum::{
    extract::{Path, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use super::{RouteError, RouteResult};
use crate::auth::AuthUser;
use crate::AppState;
use veracity_service::types::{
    PromoteWorkspaceRequest, PromoteWorkspaceResponse, PromotionResult, SeededNote, SeededSource,
    Workspace, WorkspaceDetail, WorkspaceNoteInfo, WorkspaceSourceInfo,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/workspaces", get(get_workspaces).post(create_workspace))
        .route("/workspaces/promote", post(promote_workspace))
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
    workspace_type: Option<String>,
    template: Option<String>,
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
        body.workspace_type,
        body.template,
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn get_workspace_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
    user: AuthUser,
) -> RouteResult<WorkspaceDetail> {
    veracity_service::workspace::get_workspace_detail(&state.service, &id, Some(user.id))
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn delete_workspace(
    State(state): State<AppState>,
    Path(id): Path<String>,
    user: AuthUser,
) -> RouteResult<bool> {
    veracity_service::workspace::delete_workspace(&state.service, &id, Some(user.id))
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
    user: AuthUser,
    Json(body): Json<UpdateWorkspaceBody>,
) -> RouteResult<Workspace> {
    veracity_service::workspace::update_workspace(
        &state.service,
        &id,
        Some(user.id),
        body.name,
        body.description,
    )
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
    user: AuthUser,
    Json(body): Json<AddSourceBody>,
) -> RouteResult<WorkspaceSourceInfo> {
    veracity_service::workspace::add_workspace_source(
        &state.service,
        &id,
        Some(user.id),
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
    user: AuthUser,
) -> RouteResult<Vec<WorkspaceSourceInfo>> {
    veracity_service::workspace::get_workspace_sources(&state.service, &id, Some(user.id))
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
    user: AuthUser,
    Json(body): Json<AddNoteBody>,
) -> RouteResult<WorkspaceNoteInfo> {
    veracity_service::workspace::add_workspace_note(
        &state.service,
        &id,
        Some(user.id),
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
    user: AuthUser,
) -> RouteResult<Vec<WorkspaceNoteInfo>> {
    veracity_service::workspace::get_workspace_notes(&state.service, &id, Some(user.id))
        .await
        .map(Json)
        .map_err(RouteError::from)
}

/// Promote a workbench session to a durable workspace.
///
/// Creates a workspace using the canonical fields, seeds notes/sources from the
/// payload, and optionally starts the engine (only for investigation workspaces).
/// Per the promotion contract: workspace creation and engine start are separate steps,
/// and a successfully created workspace is returned even if post-create operations fail.
async fn promote_workspace(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<PromoteWorkspaceRequest>,
) -> RouteResult<PromoteWorkspaceResponse> {
    // Validate engine.auto_start is only valid for investigation workspaces
    if body.engine.auto_start && body.workspace_type == "research" {
        return Err(RouteError(
            axum::http::StatusCode::BAD_REQUEST,
            "engine.auto_start is not valid for research workspaces".to_string(),
        ));
    }

    // Create the workspace
    let (workspace, detail) = veracity_service::workspace::promote_workspace(
        &state.service,
        body.workspace_type.clone(),
        body.template.clone(),
        body.title.clone(),
        body.description.clone(),
        Some(user.id),
        body.monitoring.enabled,
        body.engine.auto_start,
    )
    .await
    .map_err(RouteError::from)?;

    let workspace_id = workspace.id.clone();

    // Seed content from the payload (non-blocking - failures are logged but don't fail the response)
    let mut seeded_notes = 0;
    let mut seeded_sources = 0;
    let mut seeded_artifacts = 0;

    if let Some(seed) = &body.seed {
        // Extract notes from seed
        let note_contents: Vec<String> = seed
            .notes
            .iter()
            .map(|n: &SeededNote| n.content.clone())
            .collect();

        // Extract sources from seed
        let source_tuples: Vec<(String, Option<String>)> = seed
            .sources
            .iter()
            .map(|s: &SeededSource| (s.url.clone(), s.title.clone()))
            .collect();

        seeded_artifacts = seed.artifacts.len();

        // Attempt to seed content
        match veracity_service::workspace::seed_workspace_content(
            &state.service,
            &workspace_id,
            note_contents,
            source_tuples,
        )
        .await
        {
            Ok((notes, sources)) => {
                seeded_notes = notes;
                seeded_sources = sources;
            }
            Err(e) => {
                tracing::warn!(workspace_id = %workspace_id, error = %e, "Failed to seed workspace content");
            }
        }
    }

    // Determine if engine was started (based on workspace engine_status)
    let engine_started = workspace.engine_status.as_deref() == Some("active");

    let promotion_result = PromotionResult {
        seeded_sources,
        seeded_artifacts,
        seeded_notes,
        engine_started,
    };

    tracing::info!(
        workspace_id = %workspace_id,
        seeded_notes = seeded_notes,
        seeded_sources = seeded_sources,
        engine_started = engine_started,
        "Workspace promotion completed"
    );

    Ok(Json(PromoteWorkspaceResponse {
        workspace,
        detail,
        promotion_result,
    }))
}
