//! Workspace service operations backed by WorkspaceRepository.

use chrono::Utc;
use uuid::Uuid;

use veracity_core::storage::{Workspace as CoreWorkspace, WorkspaceRepository};

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{
    PromoteWorkspaceDetail, Workspace, WorkspaceDetail, WorkspaceDetailAnalysis,
    WorkspaceDetailEvidence, WorkspaceDetailSummary, WorkspaceNoteInfo, WorkspaceSourceInfo,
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

/// Verify a workspace exists and — when a `user_id` is supplied — belongs to that user.
///
/// `Some(uid)` enforces ownership: returns `NotFound` (404) when the workspace is missing
/// OR owned by another user, so the multi-tenant API never reveals the existence of another
/// tenant's workspace. `None` is the trusted single-user path (e.g. the local desktop app),
/// which only checks existence. Ownership is immutable, so this has no meaningful TOCTOU
/// window. (C2 / Veracity-qx6x)
async fn ensure_workspace_owner(
    workspaces: &dyn WorkspaceRepository,
    id: &str,
    user_id: Option<Uuid>,
) -> ServiceResult<CoreWorkspace> {
    let ws = workspaces
        .get_by_id(id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?
        .ok_or_else(|| ServiceError::NotFound(format!("Workspace not found: {id}")))?;

    if let Some(uid) = user_id {
        if ws.user_id != Some(uid) {
            return Err(ServiceError::NotFound(format!("Workspace not found: {id}")));
        }
    }

    Ok(ws)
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

/// Delete a workspace by ID (scoped to its owner).
pub async fn delete_workspace(
    state: &ServiceState,
    id: &str,
    user_id: Option<Uuid>,
) -> ServiceResult<bool> {
    ensure_workspace_owner(state.workspaces.as_ref(), id, user_id).await?;

    let uuid = Uuid::parse_str(id)
        .map_err(|_| ServiceError::NotFound(format!("Invalid workspace ID: {id}")))?;

    state
        .workspaces
        .delete(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

/// Update a workspace name and description (scoped to its owner).
pub async fn update_workspace(
    state: &ServiceState,
    id: &str,
    user_id: Option<Uuid>,
    name: String,
    description: Option<String>,
) -> ServiceResult<Workspace> {
    let mut ws = ensure_workspace_owner(state.workspaces.as_ref(), id, user_id).await?;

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
/// and investigation-aware workspace metadata.
pub async fn get_workspace_detail(
    state: &ServiceState,
    id: &str,
    user_id: Option<Uuid>,
) -> ServiceResult<WorkspaceDetail> {
    let ws = ensure_workspace_owner(state.workspaces.as_ref(), id, user_id).await?;

    let sources = state
        .workspaces
        .get_sources(id)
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
        primary_claim: None,      // Populated from investigation engine
        key_findings: Vec::new(), // Populated from investigation engine
        confidence_level: None,   // Populated from investigation engine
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
    user_id: Option<Uuid>,
    url: &str,
    title: Option<&str>,
    source_type: Option<&str>,
) -> ServiceResult<WorkspaceSourceInfo> {
    // Verify the workspace exists AND belongs to the caller
    ensure_workspace_owner(state.workspaces.as_ref(), workspace_id, user_id).await?;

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
    user_id: Option<Uuid>,
) -> ServiceResult<Vec<WorkspaceSourceInfo>> {
    ensure_workspace_owner(state.workspaces.as_ref(), workspace_id, user_id).await?;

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
    user_id: Option<Uuid>,
    content: &str,
    note_type: Option<&str>,
) -> ServiceResult<WorkspaceNoteInfo> {
    // Verify the workspace exists AND belongs to the caller
    ensure_workspace_owner(state.workspaces.as_ref(), workspace_id, user_id).await?;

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
    user_id: Option<Uuid>,
) -> ServiceResult<Vec<WorkspaceNoteInfo>> {
    ensure_workspace_owner(state.workspaces.as_ref(), workspace_id, user_id).await?;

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
                if let Ok(Some(mut updated)) = state.workspaces.get_by_id(&ws.id.to_string()).await
                {
                    updated.engine_status = Some("active".to_string());
                    let _ = state.workspaces.update(&updated).await;
                    if let Ok(Some(updated_ws)) =
                        state.workspaces.get_by_id(&ws.id.to_string()).await
                    {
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
                if let Ok(Some(mut updated)) = state.workspaces.get_by_id(&ws.id.to_string()).await
                {
                    updated.engine_status = Some("unavailable".to_string());
                    let _ = state.workspaces.update(&updated).await;
                    if let Ok(Some(updated_ws)) =
                        state.workspaces.get_by_id(&ws.id.to_string()).await
                    {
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
                if let Ok(Some(mut updated)) = state.workspaces.get_by_id(&ws.id.to_string()).await
                {
                    updated.engine_status = Some("start_failed".to_string());
                    let _ = state.workspaces.update(&updated).await;
                    if let Ok(Some(updated_ws)) =
                        state.workspaces.get_by_id(&ws.id.to_string()).await
                    {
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
async fn attempt_engine_start(_state: &ServiceState, _workspace_id: &str) -> ServiceResult<bool> {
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

#[cfg(test)]
mod ownership_tests {
    //! C2 (Veracity-qx6x): prove the workspace ownership gate. `ensure_workspace_owner`
    //! is the single chokepoint every single-item workspace operation calls first.
    use super::*;
    use async_trait::async_trait;
    use veracity_core::storage::{WorkspaceNote, WorkspaceSource};
    use veracity_core::CoreResult;

    /// Minimal mock: `get_by_id` returns a preconfigured workspace (or None); every other
    /// method is irrelevant to the ownership check and is never called by it.
    struct MockRepo {
        ws: Option<CoreWorkspace>,
    }

    #[async_trait]
    impl WorkspaceRepository for MockRepo {
        async fn get_by_id(&self, _id: &str) -> CoreResult<Option<CoreWorkspace>> {
            Ok(self.ws.clone())
        }
        async fn save(&self, _w: &CoreWorkspace) -> CoreResult<()> {
            unreachable!("not used by ensure_workspace_owner")
        }
        async fn update(&self, _w: &CoreWorkspace) -> CoreResult<()> {
            unreachable!()
        }
        async fn find_by_id(&self, _id: Uuid) -> CoreResult<Option<CoreWorkspace>> {
            unreachable!()
        }
        async fn find_all(&self, _u: Option<Uuid>) -> CoreResult<Vec<CoreWorkspace>> {
            unreachable!()
        }
        async fn delete(&self, _id: Uuid) -> CoreResult<bool> {
            unreachable!()
        }
        async fn add_source(
            &self,
            _w: &str,
            _u: &str,
            _t: Option<&str>,
            _s: Option<&str>,
        ) -> CoreResult<WorkspaceSource> {
            unreachable!()
        }
        async fn get_sources(&self, _w: &str) -> CoreResult<Vec<WorkspaceSource>> {
            unreachable!()
        }
        async fn add_note(
            &self,
            _w: &str,
            _c: &str,
            _t: Option<&str>,
        ) -> CoreResult<WorkspaceNote> {
            unreachable!()
        }
        async fn get_notes(&self, _w: &str) -> CoreResult<Vec<WorkspaceNote>> {
            unreachable!()
        }
    }

    fn ws_owned_by(owner: Option<Uuid>) -> CoreWorkspace {
        let mut w = CoreWorkspace::new("Test".to_string(), None);
        w.user_id = owner;
        w
    }

    #[tokio::test]
    async fn owner_can_access_their_workspace() {
        let owner = Uuid::new_v4();
        let repo = MockRepo {
            ws: Some(ws_owned_by(Some(owner))),
        };
        assert!(ensure_workspace_owner(&repo, "ws", Some(owner))
            .await
            .is_ok());
    }

    #[tokio::test]
    async fn other_tenant_is_denied_with_notfound() {
        // The IDOR: an authenticated attacker supplies another tenant's workspace id.
        let owner = Uuid::new_v4();
        let attacker = Uuid::new_v4();
        let repo = MockRepo {
            ws: Some(ws_owned_by(Some(owner))),
        };
        let result = ensure_workspace_owner(&repo, "ws", Some(attacker)).await;
        assert!(
            matches!(result, Err(ServiceError::NotFound(_))),
            "cross-tenant access must be NotFound (no existence leak)"
        );
    }

    #[tokio::test]
    async fn desktop_none_caller_skips_ownership() {
        // Single-user desktop passes None: existence-only, no ownership enforcement.
        let repo = MockRepo {
            ws: Some(ws_owned_by(Some(Uuid::new_v4()))),
        };
        assert!(ensure_workspace_owner(&repo, "ws", None).await.is_ok());
    }

    #[tokio::test]
    async fn missing_workspace_is_notfound() {
        let repo = MockRepo { ws: None };
        let result = ensure_workspace_owner(&repo, "ws", Some(Uuid::new_v4())).await;
        assert!(matches!(result, Err(ServiceError::NotFound(_))));
    }

    #[tokio::test]
    async fn orphan_workspace_denied_to_authenticated_tenant() {
        // A workspace with no owner (user_id = None) must not be reachable by an
        // authenticated multi-tenant caller.
        let repo = MockRepo {
            ws: Some(ws_owned_by(None)),
        };
        let result = ensure_workspace_owner(&repo, "ws", Some(Uuid::new_v4())).await;
        assert!(matches!(result, Err(ServiceError::NotFound(_))));
    }
}
