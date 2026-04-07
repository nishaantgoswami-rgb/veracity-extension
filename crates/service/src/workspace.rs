//! Workspace service operations backed by WorkspaceRepository.

use chrono::Utc;
use uuid::Uuid;

use veracity_core::storage::Workspace as CoreWorkspace;

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{
    PromoteWorkspaceDetail, Workspace, WorkspaceDetail, WorkspaceDetailAnalysis, WorkspaceDetailEvidence,
    WorkspaceDetailSummary, WorkspaceNoteInfo, WorkspaceSourceInfo,
};

/// Convert a core Workspace to the service DTO.
fn to_dto(ws: CoreWorkspace) -> Workspace {
    Workspace {
        id: ws.id.to_string(),
        name: ws.name,
        description: ws.description,
        topics: ws.topics,
        session_count: ws.session_count,
        template: ws.template,
        workspace_type: ws.workspace_type,
        status: ws.status,
        monitoring_enabled: ws.monitoring_enabled,
        engine_status: ws.engine_status,
        last_reviewed_at: ws.last_reviewed_at.map(|dt| dt.to_rfc3339()),
        created_at: ws.created_at.to_rfc3339(),
        updated_at: ws.updated_at.to_rfc3339(),
    }
}

/// Create a new research workspace.
pub async fn create_workspace(
    state: &ServiceState,
    name: String,
    description: Option<String>,
    user_id: Option<Uuid>,
    workspace_type: Option<String>,
    template: Option<String>,
) -> ServiceResult<Workspace> {
    let mut ws = CoreWorkspace::new(name, description);
    ws.user_id = user_id;
    ws.workspace_type = workspace_type.unwrap_or_else(|| "research".to_string());
    ws.template = template;

    state
        .workspaces
        .save(&ws)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(id = %ws.id, name = %ws.name, workspace_type = %ws.workspace_type, "Created workspace");
    Ok(to_dto(ws))
}

/// Get all workspaces for a user.
pub async fn get_workspaces(
    state: &ServiceState,
    user_id: Option<Uuid>,
) -> ServiceResult<Vec<Workspace>> {
    let workspaces = state
        .workspaces
        .find_all(user_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    Ok(workspaces.into_iter().map(to_dto).collect())
}

/// Delete a workspace by ID.
pub async fn delete_workspace(state: &ServiceState, id: &str) -> ServiceResult<bool> {
    let uuid = Uuid::parse_str(id)
        .map_err(|_| ServiceError::NotFound(format!("Invalid workspace ID: {id}")))?;

    state
        .workspaces
        .delete(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

/// Update a workspace name and description.
pub async fn update_workspace(
    state: &ServiceState,
    id: &str,
    name: String,
    description: Option<String>,
) -> ServiceResult<Workspace> {
    let uuid = Uuid::parse_str(id)
        .map_err(|_| ServiceError::NotFound(format!("Invalid workspace ID: {id}")))?;

    let mut ws = state
        .workspaces
        .find_by_id(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("Workspace not found: {id}")))?;

    ws.name = name;
    ws.description = description;
    ws.updated_at = Utc::now();

    state
        .workspaces
        .update(&ws)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(id = %id, "Updated workspace");
    Ok(to_dto(ws))
}

/// Get a workspace by ID with canonical Block 2 detail shape.
/// Builds the detail response from persisted workspace state, current sources,
/// current notes, and investigation-aware workspace metadata.
pub async fn get_workspace_detail(
    state: &ServiceState,
    id: &str,
) -> ServiceResult<WorkspaceDetail> {
    let ws = state
        .workspaces
        .get_by_id(id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("Workspace not found: {id}")))?;

    let sources = state
        .workspaces
        .get_sources(id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    let notes = state
        .workspaces
        .get_notes(id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    // Build source info list
    let source_infos: Vec<WorkspaceSourceInfo> = sources
        .into_iter()
        .map(|s| WorkspaceSourceInfo {
            id: s.id,
            workspace_id: s.workspace_id,
            url: s.url,
            title: s.title,
            source_type: s.source_type,
            added_at: s.added_at,
        })
        .collect();

    // Build summary section from workspace metadata
    let summary = WorkspaceDetailSummary {
        overview: ws.description.clone(),
        focus_areas: ws.topics.clone(),
        tags: Vec::new(), // Tags may be populated from later blocks
    };

    // Build analysis section (placeholders for Block 1 - richer content from later blocks)
    let analysis = WorkspaceDetailAnalysis {
        primary_claim: None,     // Populated from investigation engine
        key_findings: Vec::new(), // Populated from investigation engine
        confidence_level: None,  // Populated from investigation engine
    };

    // Evidence section is empty for now - populated from later blocks
    let evidence: Vec<WorkspaceDetailEvidence> = Vec::new();

    Ok(WorkspaceDetail {
        workspace: to_dto(ws),
        summary,
        analysis,
        sources: source_infos,
        evidence,
        article_count: 0, // Article count populated from later blocks
    })
}

/// Add a source to a workspace.
pub async fn add_workspace_source(
    state: &ServiceState,
    workspace_id: &str,
    url: &str,
    title: Option<&str>,
    source_type: Option<&str>,
) -> ServiceResult<WorkspaceSourceInfo> {
    // Verify workspace exists
    state
        .workspaces
        .get_by_id(workspace_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("Workspace not found: {workspace_id}")))?;

    let source = state
        .workspaces
        .add_source(workspace_id, url, title, source_type)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(workspace_id = %workspace_id, url = %url, "Added workspace source");

    Ok(WorkspaceSourceInfo {
        id: source.id,
        workspace_id: source.workspace_id,
        url: source.url,
        title: source.title,
        source_type: source.source_type,
        added_at: source.added_at,
    })
}

/// Get all sources for a workspace.
pub async fn get_workspace_sources(
    state: &ServiceState,
    workspace_id: &str,
) -> ServiceResult<Vec<WorkspaceSourceInfo>> {
    let sources = state
        .workspaces
        .get_sources(workspace_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    Ok(sources
        .into_iter()
        .map(|s| WorkspaceSourceInfo {
            id: s.id,
            workspace_id: s.workspace_id,
            url: s.url,
            title: s.title,
            source_type: s.source_type,
            added_at: s.added_at,
        })
        .collect())
}

/// Add a note to a workspace.
pub async fn add_workspace_note(
    state: &ServiceState,
    workspace_id: &str,
    content: &str,
    note_type: Option<&str>,
) -> ServiceResult<WorkspaceNoteInfo> {
    // Verify workspace exists
    state
        .workspaces
        .get_by_id(workspace_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("Workspace not found: {workspace_id}")))?;

    let note = state
        .workspaces
        .add_note(workspace_id, content, note_type)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(workspace_id = %workspace_id, "Added workspace note");

    Ok(WorkspaceNoteInfo {
        id: note.id,
        workspace_id: note.workspace_id,
        content: note.content,
        note_type: note.note_type,
        created_at: note.created_at,
        updated_at: note.updated_at,
    })
}

/// Get all notes for a workspace.
pub async fn get_workspace_notes(
    state: &ServiceState,
    workspace_id: &str,
) -> ServiceResult<Vec<WorkspaceNoteInfo>> {
    let notes = state
        .workspaces
        .get_notes(workspace_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    Ok(notes
        .into_iter()
        .map(|n| WorkspaceNoteInfo {
            id: n.id,
            workspace_id: n.workspace_id,
            content: n.content,
            note_type: n.note_type,
            created_at: n.created_at,
            updated_at: n.updated_at,
        })
        .collect())
}

/// Promote a workbench session to a durable workspace.
/// Creates the workspace with canonical fields, seeds content, and optionally starts the engine.
///
/// Per ADR-0019 and investigation-engine-integration-contract:
/// - Only `investigation` workspaces may request engine startup
/// - Engine-start failures are recoverable post-create failures (workspace is NOT rolled back)
/// - The engine is projected as workspace behavior, not a separate product object
pub async fn promote_workspace(
    state: &ServiceState,
    workspace_type: String,
    template: Option<String>,
    name: String,
    description: Option<String>,
    user_id: Option<Uuid>,
    monitoring_enabled: bool,
    auto_start_engine: bool,
) -> ServiceResult<(Workspace, PromoteWorkspaceDetail)> {
    // Validate workspace_type
    if workspace_type != "research" && workspace_type != "investigation" {
        return Err(ServiceError::InvalidInput(format!(
            "Invalid workspace_type: {}. Must be 'research' or 'investigation'",
            workspace_type
        )));
    }

    // Per contract: only investigation workspaces may request engine startup
    let should_start_engine = workspace_type == "investigation" && auto_start_engine;

    // Create the workspace first (engine status will be updated after start attempt)
    let mut ws = CoreWorkspace::new(name.clone(), description.clone());
    ws.user_id = user_id;
    ws.workspace_type = workspace_type.clone();
    ws.template = template.clone();
    ws.monitoring_enabled = monitoring_enabled;

    // Tentatively set engine status to "starting" for investigation workspaces
    if should_start_engine {
        ws.engine_status = Some("starting".to_string());
    }

    state
        .workspaces
        .save(&ws)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(
        id = %ws.id,
        name = %ws.name,
        workspace_type = %ws.workspace_type,
        should_start_engine = should_start_engine,
        "Promoted to workspace"
    );

    // Attempt to start the engine (recoverable failure per contract)
    // If this fails, workspace stays created - engine failure is logged but not propagated
    let engine_started = if should_start_engine {
        match attempt_engine_start(state, &ws.id.to_string()).await {
            Ok(true) => {
                // Update workspace status to active
                if let Ok(Some(mut updated)) = state.workspaces.get_by_id(&ws.id.to_string()).await {
                    updated.engine_status = Some("active".to_string());
                    let _ = state.workspaces.update(&updated).await;
                    if let Ok(Some(updated_ws)) = state.workspaces.get_by_id(&ws.id.to_string()).await {
                        ws = updated_ws;
                    }
                }
                true
            }
            Ok(false) => {
                // Engine not available - mark as unavailable, keep workspace
                tracing::warn!(
                    workspace_id = %ws.id,
                    "Engine not available, workspace created without active engine"
                );
                if let Ok(Some(mut updated)) = state.workspaces.get_by_id(&ws.id.to_string()).await {
                    updated.engine_status = Some("unavailable".to_string());
                    let _ = state.workspaces.update(&updated).await;
                    if let Ok(Some(updated_ws)) = state.workspaces.get_by_id(&ws.id.to_string()).await {
                        ws = updated_ws;
                    }
                }
                false
            }
            Err(e) => {
                // Engine start failed - recoverable failure, workspace stays
                tracing::error!(
                    workspace_id = %ws.id,
                    error = %e,
                    "Engine start failed, workspace created with degraded state"
                );
                if let Ok(Some(mut updated)) = state.workspaces.get_by_id(&ws.id.to_string()).await {
                    updated.engine_status = Some("start_failed".to_string());
                    let _ = state.workspaces.update(&updated).await;
                    if let Ok(Some(updated_ws)) = state.workspaces.get_by_id(&ws.id.to_string()).await {
                        ws = updated_ws;
                    }
                }
                false
            }
        }
    } else {
        false
    };

    tracing::info!(
        workspace_id = %ws.id,
        engine_started = engine_started,
        engine_status = ?ws.engine_status,
        "Workspace promotion completed"
    );

    let workspace_dto = to_dto(ws.clone());

    // Build detail response per promotion contract (empty/defaults, not fabricated)
    let detail = PromoteWorkspaceDetail {
        summary: None,
        analysis: None,
        sources: Vec::new(),
        evidence: Vec::new(),
    };

    Ok((workspace_dto, detail))
}

/// Attempt to start the investigation engine for a workspace.
/// Returns Ok(true) if engine started, Ok(false) if unavailable, Err if failed.
/// Per contract: failures are recoverable - workspace stays created regardless.
async fn attempt_engine_start(
    _state: &ServiceState,
    _workspace_id: &str,
) -> ServiceResult<bool> {
    // Note: Actual engine start is handled by the API layer via HTTP to the Python engine.
    // This function represents the contract point where engine availability would be checked.
    // For now, return Ok(false) to indicate engine should be started via API layer.
    // 
    // In a future iteration, this could make an HTTP call to check engine availability
    // or directly invoke the engine registry if co-located.
    Ok(false)
}

/// Seed notes and sources into a workspace after promotion.
pub async fn seed_workspace_content(
    state: &ServiceState,
    workspace_id: &str,
    notes: Vec<String>,
    sources: Vec<(String, Option<String>)>,
) -> ServiceResult<(usize, usize)> {
    let mut seeded_notes = 0;
    let mut seeded_sources = 0;

    // Seed notes
    for content in notes {
        if let Err(e) = state
            .workspaces
            .add_note(workspace_id, &content, None)
            .await
        {
            tracing::warn!(workspace_id = %workspace_id, error = %e, "Failed to seed note");
        } else {
            seeded_notes += 1;
        }
    }

    // Seed sources
    for (url, title) in sources {
        if let Err(e) = state
            .workspaces
            .add_source(workspace_id, &url, title.as_deref(), None)
            .await
        {
            tracing::warn!(workspace_id = %workspace_id, url = %url, error = %e, "Failed to seed source");
        } else {
            seeded_sources += 1;
        }
    }

    tracing::info!(
        workspace_id = %workspace_id,
        seeded_notes = seeded_notes,
        seeded_sources = seeded_sources,
        "Seeded workspace content"
    );

    Ok((seeded_notes, seeded_sources))
}
