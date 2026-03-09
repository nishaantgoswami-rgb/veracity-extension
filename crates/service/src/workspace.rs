//! Workspace service operations backed by WorkspaceRepository.

use chrono::Utc;
use uuid::Uuid;

use veracity_core::storage::Workspace as CoreWorkspace;

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::Workspace;

/// Convert a core Workspace to the service DTO.
fn to_dto(ws: CoreWorkspace) -> Workspace {
    Workspace {
        id: ws.id.to_string(),
        name: ws.name,
        description: ws.description,
        topics: ws.topics,
        session_count: ws.session_count,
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
) -> ServiceResult<Workspace> {
    let mut ws = CoreWorkspace::new(name, description);
    ws.user_id = user_id;

    state
        .workspaces
        .save(&ws)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(id = %ws.id, name = %ws.name, "Created workspace");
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
