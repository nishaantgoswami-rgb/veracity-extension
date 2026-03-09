//! Workspace service operations.
//!
//! Currently in-memory storage. Will be backed by WorkspaceRepository
//! in Phase 2 for persistence.

use chrono::{DateTime, Utc};
use std::collections::HashMap;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::error::{ServiceError, ServiceResult};
use crate::types::Workspace;

/// In-memory workspace storage (will be replaced by WorkspaceRepository).
static WORKSPACES: std::sync::LazyLock<RwLock<HashMap<String, Workspace>>> =
    std::sync::LazyLock::new(|| RwLock::new(HashMap::new()));

/// Create a new research workspace.
pub async fn create_workspace(
    name: String,
    description: Option<String>,
) -> ServiceResult<Workspace> {
    let id = Uuid::new_v4().to_string();
    let now: DateTime<Utc> = Utc::now();
    let now_str = now.to_rfc3339();

    let workspace = Workspace {
        id: id.clone(),
        name: name.clone(),
        description,
        topics: vec![],
        session_count: 0,
        created_at: now_str.clone(),
        updated_at: now_str,
    };

    let mut workspaces = WORKSPACES.write().await;
    workspaces.insert(id, workspace.clone());

    tracing::info!(name = %name, id = %workspace.id, "Created workspace");
    Ok(workspace)
}

/// Get all workspaces, sorted by most recently updated.
pub async fn get_workspaces() -> ServiceResult<Vec<Workspace>> {
    let workspaces = WORKSPACES.read().await;
    let mut result: Vec<Workspace> = workspaces.values().cloned().collect();
    result.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    tracing::debug!(count = result.len(), "Fetched workspaces");
    Ok(result)
}

/// Delete a workspace by ID.
pub async fn delete_workspace(id: &str) -> ServiceResult<bool> {
    let mut workspaces = WORKSPACES.write().await;
    let removed = workspaces.remove(id).is_some();
    if removed {
        tracing::info!(id = %id, "Deleted workspace");
    }
    Ok(removed)
}

/// Update a workspace.
pub async fn update_workspace(
    id: &str,
    name: String,
    description: Option<String>,
) -> ServiceResult<Workspace> {
    let mut workspaces = WORKSPACES.write().await;

    let workspace = workspaces
        .get_mut(id)
        .ok_or_else(|| ServiceError::NotFound(format!("Workspace not found: {}", id)))?;

    workspace.name = name;
    workspace.description = description;
    workspace.updated_at = Utc::now().to_rfc3339();

    tracing::info!(id = %id, "Updated workspace");
    Ok(workspace.clone())
}
