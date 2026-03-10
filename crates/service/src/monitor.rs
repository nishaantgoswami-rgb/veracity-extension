//! Monitor service operations.

use uuid::Uuid;

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;

#[derive(serde::Serialize)]
pub struct MonitorUpdate {
    pub id: String,
    pub workspace_id: String,
    pub source_url: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub detected_at: String,
    pub acknowledged: bool,
}

pub async fn get_updates(
    state: &ServiceState,
    workspace_id: &str,
    include_acknowledged: bool,
) -> ServiceResult<Vec<MonitorUpdate>> {
    let uuid = Uuid::parse_str(workspace_id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid workspace ID: {}", e)))?;

    let updates = state
        .monitor
        .get_updates(uuid, include_acknowledged)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    Ok(updates
        .into_iter()
        .map(|u| MonitorUpdate {
            id: u.id.to_string(),
            workspace_id: u.workspace_id.to_string(),
            source_url: u.source_url,
            title: u.title,
            summary: u.summary,
            detected_at: u.detected_at.to_rfc3339(),
            acknowledged: u.acknowledged,
        })
        .collect())
}

pub async fn count_unacknowledged(state: &ServiceState) -> ServiceResult<usize> {
    state
        .monitor
        .count_unacknowledged()
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

pub async fn acknowledge_update(state: &ServiceState, id: &str) -> ServiceResult<bool> {
    let uuid = Uuid::parse_str(id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid update ID: {}", e)))?;

    state
        .monitor
        .acknowledge(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

pub async fn acknowledge_all(state: &ServiceState, workspace_id: &str) -> ServiceResult<usize> {
    let uuid = Uuid::parse_str(workspace_id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid workspace ID: {}", e)))?;

    state
        .monitor
        .acknowledge_all(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

pub async fn toggle_monitoring(
    state: &ServiceState,
    workspace_id: &str,
    enabled: bool,
) -> ServiceResult<bool> {
    let uuid = Uuid::parse_str(workspace_id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid workspace ID: {}", e)))?;

    state
        .monitor
        .toggle_monitoring(uuid, enabled)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(workspace_id = %workspace_id, enabled = %enabled, "Toggled workspace monitoring");
    Ok(enabled)
}
