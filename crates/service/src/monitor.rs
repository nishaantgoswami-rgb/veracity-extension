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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use tokio::sync::RwLock;

    use chrono::Utc;
    use uuid::Uuid;
    use veracity_core::storage::sqlite::{
        SqliteArticleRepository, SqliteClaimRepository, SqliteEvidenceChainRepository,
        SqliteMediaRepository, SqliteMonitorRepository, SqlitePool, SqliteReadStateRepository,
        SqliteSubscriptionRepository, SqliteTopicRepository, SqliteWorkspaceRepository,
    };
    use veracity_core::storage::{
        ArticleRepository, ClaimRepository, EvidenceChainRepository, MediaRepository,
        MonitorRepository, ReadStateRepository, SubscriptionRepository, TopicRepository,
        WorkspaceRepository,
    };
    use veracity_core::storage::{Workspace, WorkspaceUpdate};
    use veracity_core::NoteMatcher;

    use super::*;
    use crate::state::{AppSettings, ServiceState};

    /// Build a real ServiceState backed by an in-memory SQLite database.
    async fn build_test_state() -> ServiceState {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create in-memory pool");

        ServiceState {
            articles: Arc::new(SqliteArticleRepository::new(pool.clone()))
                as Arc<dyn ArticleRepository>,
            subscriptions: Arc::new(SqliteSubscriptionRepository::new(pool.clone()))
                as Arc<dyn SubscriptionRepository>,
            topics: Arc::new(SqliteTopicRepository::new(pool.clone())) as Arc<dyn TopicRepository>,
            media: Arc::new(SqliteMediaRepository::new(pool.clone())) as Arc<dyn MediaRepository>,
            claims: Arc::new(SqliteClaimRepository::new(pool.clone())) as Arc<dyn ClaimRepository>,
            evidence_chains: Arc::new(SqliteEvidenceChainRepository::new(pool.clone()))
                as Arc<dyn EvidenceChainRepository>,
            workspaces: Arc::new(SqliteWorkspaceRepository::new(pool.clone()))
                as Arc<dyn WorkspaceRepository>,
            read_state: Arc::new(SqliteReadStateRepository::new(pool.clone()))
                as Arc<dyn ReadStateRepository>,
            monitor: Arc::new(SqliteMonitorRepository::new(pool.clone()))
                as Arc<dyn MonitorRepository>,
            note_matcher: RwLock::new(NoteMatcher::new()),
            http_client: reqwest::Client::new(),
            cn_api_url: "https://vcn.test.dev".to_string(),
            settings: RwLock::new(AppSettings::default()),
        }
    }

    /// Helper: create a workspace via the repository and return its UUID string.
    async fn create_workspace(state: &ServiceState, name: &str) -> String {
        let ws = Workspace::new(name, None);
        state
            .workspaces
            .save(&ws)
            .await
            .expect("Failed to save workspace");
        ws.id.to_string()
    }

    /// Helper: insert a workspace update directly via the monitor repository.
    async fn insert_update(state: &ServiceState, workspace_id: &str) -> Uuid {
        let ws_uuid = Uuid::parse_str(workspace_id).unwrap();
        let update = WorkspaceUpdate {
            id: Uuid::new_v4(),
            workspace_id: ws_uuid,
            source_url: "https://example.com/source".to_string(),
            title: Some("Test update".to_string()),
            summary: Some("Summary".to_string()),
            detected_at: Utc::now(),
            acknowledged: false,
        };
        state
            .monitor
            .save_update(&update)
            .await
            .expect("Failed to save update");
        update.id
    }

    #[tokio::test]
    async fn test_count_unacknowledged_empty_db() {
        let state = build_test_state().await;
        let count = count_unacknowledged(&state).await.expect("Failed to count");
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn test_toggle_monitoring_valid_workspace() {
        let state = build_test_state().await;
        let ws_id = create_workspace(&state, "Toggle Test").await;

        let result = toggle_monitoring(&state, &ws_id, true)
            .await
            .expect("Failed to toggle");
        assert!(result);

        // Verify it was actually toggled by checking monitored IDs
        let monitored = state
            .monitor
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert_eq!(monitored.len(), 1);

        let result = toggle_monitoring(&state, &ws_id, false)
            .await
            .expect("Failed to toggle off");
        assert!(!result);

        let monitored = state
            .monitor
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert!(monitored.is_empty());
    }

    #[tokio::test]
    async fn test_toggle_monitoring_invalid_workspace_id() {
        let state = build_test_state().await;
        let result = toggle_monitoring(&state, "not-a-uuid", true).await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ServiceError::InvalidInput(msg) => assert!(msg.contains("Invalid workspace ID")),
            other => panic!("Expected InvalidInput, got: {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_acknowledge_update_valid() {
        let state = build_test_state().await;
        let ws_id = create_workspace(&state, "Ack Test").await;
        let update_id = insert_update(&state, &ws_id).await;

        let result = acknowledge_update(&state, &update_id.to_string())
            .await
            .expect("Failed to acknowledge");
        assert!(result);

        // Count should be 0 after acknowledging the only update
        let count = count_unacknowledged(&state).await.expect("Failed to count");
        assert_eq!(count, 0);
    }

    #[tokio::test]
    async fn test_acknowledge_update_invalid_id() {
        let state = build_test_state().await;
        let result = acknowledge_update(&state, "bad-id").await;
        assert!(result.is_err());
        match result.unwrap_err() {
            ServiceError::InvalidInput(msg) => assert!(msg.contains("Invalid update ID")),
            other => panic!("Expected InvalidInput, got: {:?}", other),
        }
    }

    #[tokio::test]
    async fn test_acknowledge_update_nonexistent() {
        let state = build_test_state().await;
        let random_uuid = Uuid::new_v4().to_string();
        let result = acknowledge_update(&state, &random_uuid)
            .await
            .expect("Should not error for valid UUID");
        // Returns false because no row was affected
        assert!(!result);
    }

    #[tokio::test]
    async fn test_get_updates_for_workspace() {
        let state = build_test_state().await;
        let ws_id = create_workspace(&state, "Updates Test").await;

        // Insert two updates
        insert_update(&state, &ws_id).await;
        insert_update(&state, &ws_id).await;

        let updates = get_updates(&state, &ws_id, false)
            .await
            .expect("Failed to get updates");
        assert_eq!(updates.len(), 2);
        assert_eq!(updates[0].workspace_id, ws_id);
        assert!(!updates[0].acknowledged);
    }

    #[tokio::test]
    async fn test_acknowledge_all_for_workspace() {
        let state = build_test_state().await;
        let ws_id = create_workspace(&state, "Ack All Test").await;

        insert_update(&state, &ws_id).await;
        insert_update(&state, &ws_id).await;
        insert_update(&state, &ws_id).await;

        let count = acknowledge_all(&state, &ws_id)
            .await
            .expect("Failed to acknowledge all");
        assert_eq!(count, 3);

        let remaining = count_unacknowledged(&state).await.expect("Failed to count");
        assert_eq!(remaining, 0);
    }
}
