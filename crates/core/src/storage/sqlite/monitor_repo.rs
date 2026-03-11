//! SQLite implementation of the MonitorRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::MonitorRepository;
use crate::storage::types::WorkspaceUpdate;
use crate::CoreResult;

use super::connection::SqlitePool;

pub struct SqliteMonitorRepository {
    pool: SqlitePool,
}

impl SqliteMonitorRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl MonitorRepository for SqliteMonitorRepository {
    async fn save_update(&self, update: &WorkspaceUpdate) -> CoreResult<()> {
        sqlx::query(
            r#"INSERT INTO workspace_updates (id, workspace_id, source_url, title, summary, detected_at, acknowledged)
               VALUES (?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(update.id.to_string())
        .bind(update.workspace_id.to_string())
        .bind(&update.source_url)
        .bind(&update.title)
        .bind(&update.summary)
        .bind(update.detected_at.to_rfc3339())
        .bind(update.acknowledged)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save workspace update: {e}")))?;
        Ok(())
    }

    async fn get_updates(
        &self,
        workspace_id: Uuid,
        include_acknowledged: bool,
    ) -> CoreResult<Vec<WorkspaceUpdate>> {
        let query = if include_acknowledged {
            "SELECT * FROM workspace_updates WHERE workspace_id = ? ORDER BY detected_at DESC"
        } else {
            "SELECT * FROM workspace_updates WHERE workspace_id = ? AND acknowledged = 0 ORDER BY detected_at DESC"
        };
        let rows = sqlx::query(query)
            .bind(workspace_id.to_string())
            .fetch_all(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to get workspace updates: {e}"))
            })?;

        rows.iter().map(row_to_update).collect()
    }

    async fn count_unacknowledged(&self) -> CoreResult<usize> {
        let row =
            sqlx::query("SELECT COUNT(*) as count FROM workspace_updates WHERE acknowledged = 0")
                .fetch_one(self.pool.pool())
                .await
                .map_err(|e| crate::CoreError::Storage(format!("Failed to count updates: {e}")))?;
        let count: i64 = row.get("count");
        Ok(count as usize)
    }

    async fn acknowledge(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("UPDATE workspace_updates SET acknowledged = 1 WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to acknowledge update: {e}")))?;
        Ok(result.rows_affected() > 0)
    }

    async fn acknowledge_all(&self, workspace_id: Uuid) -> CoreResult<usize> {
        let result = sqlx::query(
            "UPDATE workspace_updates SET acknowledged = 1 WHERE workspace_id = ? AND acknowledged = 0",
        )
        .bind(workspace_id.to_string())
        .execute(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to acknowledge updates: {e}"))
        })?;
        Ok(result.rows_affected() as usize)
    }

    async fn get_monitored_workspace_ids(&self) -> CoreResult<Vec<Uuid>> {
        let rows = sqlx::query("SELECT id FROM workspaces WHERE monitoring_enabled = 1")
            .fetch_all(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to get monitored workspaces: {e}"))
            })?;
        rows.iter()
            .map(|row| {
                let id_str: String = row.get("id");
                Uuid::parse_str(&id_str)
                    .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))
            })
            .collect()
    }

    async fn toggle_monitoring(&self, workspace_id: Uuid, enabled: bool) -> CoreResult<()> {
        sqlx::query("UPDATE workspaces SET monitoring_enabled = ? WHERE id = ?")
            .bind(enabled)
            .bind(workspace_id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to toggle monitoring: {e}")))?;
        Ok(())
    }
}

fn row_to_update(row: &sqlx::sqlite::SqliteRow) -> CoreResult<WorkspaceUpdate> {
    let id_str: String = row.get("id");
    let ws_id_str: String = row.get("workspace_id");
    let detected_at_str: String = row.get("detected_at");

    Ok(WorkspaceUpdate {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid update UUID: {e}")))?,
        workspace_id: Uuid::parse_str(&ws_id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?,
        source_url: row.get("source_url"),
        title: row.get("title"),
        summary: row.get("summary"),
        detected_at: DateTime::parse_from_rfc3339(&detected_at_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid detected_at: {e}")))?
            .with_timezone(&Utc),
        acknowledged: row.get("acknowledged"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::sqlite::workspace_repo::SqliteWorkspaceRepository;
    use crate::storage::traits::WorkspaceRepository;
    use crate::storage::types::Workspace;

    /// Create an in-memory pool and both workspace + monitor repos.
    /// A workspace must exist before inserting updates (foreign key constraint).
    async fn setup() -> (
        SqlitePool,
        SqliteWorkspaceRepository,
        SqliteMonitorRepository,
    ) {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create in-memory pool");
        let ws_repo = SqliteWorkspaceRepository::new(pool.clone());
        let mon_repo = SqliteMonitorRepository::new(pool.clone());
        (pool, ws_repo, mon_repo)
    }

    /// Helper: create a workspace and return its UUID.
    async fn create_workspace(ws_repo: &SqliteWorkspaceRepository, name: &str) -> Uuid {
        let ws = Workspace::new(name, Some(format!("{name} description")));
        ws_repo.save(&ws).await.expect("Failed to save workspace");
        ws.id
    }

    /// Helper: build a WorkspaceUpdate for a given workspace.
    fn make_update(workspace_id: Uuid, source_url: &str) -> WorkspaceUpdate {
        WorkspaceUpdate {
            id: Uuid::new_v4(),
            workspace_id,
            source_url: source_url.to_string(),
            title: Some(format!("Update from {source_url}")),
            summary: Some("Summary of changes".to_string()),
            detected_at: Utc::now(),
            acknowledged: false,
        }
    }

    #[tokio::test]
    async fn test_insert_update_and_get_updates() {
        let (_pool, ws_repo, mon_repo) = setup().await;
        let ws_id = create_workspace(&ws_repo, "Monitor Test").await;

        let update = make_update(ws_id, "https://example.com/page1");
        mon_repo
            .save_update(&update)
            .await
            .expect("Failed to save update");

        // Retrieve unacknowledged updates only
        let updates = mon_repo
            .get_updates(ws_id, false)
            .await
            .expect("Failed to get updates");
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].id, update.id);
        assert_eq!(updates[0].workspace_id, ws_id);
        assert_eq!(updates[0].source_url, "https://example.com/page1");
        assert_eq!(
            updates[0].title,
            Some("Update from https://example.com/page1".to_string())
        );
        assert_eq!(updates[0].summary, Some("Summary of changes".to_string()));
        assert!(!updates[0].acknowledged);

        // Retrieve including acknowledged (should also return the one unacknowledged)
        let all = mon_repo
            .get_updates(ws_id, true)
            .await
            .expect("Failed to get all updates");
        assert_eq!(all.len(), 1);
    }

    #[tokio::test]
    async fn test_count_unacknowledged() {
        let (_pool, ws_repo, mon_repo) = setup().await;
        let ws_id = create_workspace(&ws_repo, "Count Test").await;

        // Initially zero
        let count = mon_repo
            .count_unacknowledged()
            .await
            .expect("Failed to count");
        assert_eq!(count, 0);

        // Insert three unacknowledged updates
        for i in 0..3 {
            let update = make_update(ws_id, &format!("https://example.com/page{i}"));
            mon_repo
                .save_update(&update)
                .await
                .expect("Failed to save update");
        }

        let count = mon_repo
            .count_unacknowledged()
            .await
            .expect("Failed to count");
        assert_eq!(count, 3);

        // Insert one pre-acknowledged update
        let mut acked = make_update(ws_id, "https://example.com/old");
        acked.acknowledged = true;
        mon_repo
            .save_update(&acked)
            .await
            .expect("Failed to save acked update");

        // Should still be 3 unacknowledged
        let count = mon_repo
            .count_unacknowledged()
            .await
            .expect("Failed to count");
        assert_eq!(count, 3);
    }

    #[tokio::test]
    async fn test_acknowledge_single() {
        let (_pool, ws_repo, mon_repo) = setup().await;
        let ws_id = create_workspace(&ws_repo, "Ack Test").await;

        let update = make_update(ws_id, "https://example.com/ack");
        mon_repo
            .save_update(&update)
            .await
            .expect("Failed to save update");

        // Acknowledge it
        let result = mon_repo
            .acknowledge(update.id)
            .await
            .expect("Failed to acknowledge");
        assert!(result);

        // Should no longer appear in unacknowledged list
        let unacked = mon_repo
            .get_updates(ws_id, false)
            .await
            .expect("Failed to get updates");
        assert!(unacked.is_empty());

        // Should still appear when including acknowledged
        let all = mon_repo
            .get_updates(ws_id, true)
            .await
            .expect("Failed to get all updates");
        assert_eq!(all.len(), 1);
        assert!(all[0].acknowledged);

        // Acknowledging a non-existent ID returns false
        let bogus = mon_repo
            .acknowledge(Uuid::new_v4())
            .await
            .expect("Failed to acknowledge bogus");
        assert!(!bogus);
    }

    #[tokio::test]
    async fn test_acknowledge_all() {
        let (_pool, ws_repo, mon_repo) = setup().await;
        let ws_id = create_workspace(&ws_repo, "Ack All Test").await;
        let other_ws_id = create_workspace(&ws_repo, "Other WS").await;

        // Insert 3 updates for our workspace and 1 for another
        for i in 0..3 {
            let update = make_update(ws_id, &format!("https://example.com/multi{i}"));
            mon_repo
                .save_update(&update)
                .await
                .expect("Failed to save update");
        }
        let other_update = make_update(other_ws_id, "https://example.com/other");
        mon_repo
            .save_update(&other_update)
            .await
            .expect("Failed to save other update");

        // Acknowledge all for our workspace
        let count = mon_repo
            .acknowledge_all(ws_id)
            .await
            .expect("Failed to acknowledge all");
        assert_eq!(count, 3);

        // Our workspace: 0 unacknowledged
        let unacked = mon_repo
            .get_updates(ws_id, false)
            .await
            .expect("Failed to get updates");
        assert!(unacked.is_empty());

        // Other workspace: still 1 unacknowledged
        let other_unacked = mon_repo
            .get_updates(other_ws_id, false)
            .await
            .expect("Failed to get other updates");
        assert_eq!(other_unacked.len(), 1);

        // Global count should be 1
        let global = mon_repo
            .count_unacknowledged()
            .await
            .expect("Failed to count");
        assert_eq!(global, 1);
    }

    #[tokio::test]
    async fn test_toggle_monitoring() {
        let (_pool, ws_repo, mon_repo) = setup().await;
        let ws_id = create_workspace(&ws_repo, "Toggle Test").await;

        // By default monitoring is disabled
        let monitored = mon_repo
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert!(monitored.is_empty());

        // Enable monitoring
        mon_repo
            .toggle_monitoring(ws_id, true)
            .await
            .expect("Failed to enable monitoring");

        let monitored = mon_repo
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert_eq!(monitored.len(), 1);
        assert_eq!(monitored[0], ws_id);

        // Disable monitoring
        mon_repo
            .toggle_monitoring(ws_id, false)
            .await
            .expect("Failed to disable monitoring");

        let monitored = mon_repo
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert!(monitored.is_empty());
    }

    #[tokio::test]
    async fn test_get_monitoring_enabled_default_and_toggled() {
        let (_pool, ws_repo, mon_repo) = setup().await;

        // Create two workspaces
        let ws1 = create_workspace(&ws_repo, "WS 1").await;
        let ws2 = create_workspace(&ws_repo, "WS 2").await;

        // Neither should be monitored by default
        let monitored = mon_repo
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert!(monitored.is_empty());

        // Enable monitoring on ws1 only
        mon_repo
            .toggle_monitoring(ws1, true)
            .await
            .expect("Failed to enable ws1 monitoring");

        let monitored = mon_repo
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert_eq!(monitored.len(), 1);
        assert_eq!(monitored[0], ws1);

        // Enable ws2 as well
        mon_repo
            .toggle_monitoring(ws2, true)
            .await
            .expect("Failed to enable ws2 monitoring");

        let monitored = mon_repo
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert_eq!(monitored.len(), 2);
        assert!(monitored.contains(&ws1));
        assert!(monitored.contains(&ws2));

        // Disable ws1, ws2 should remain
        mon_repo
            .toggle_monitoring(ws1, false)
            .await
            .expect("Failed to disable ws1 monitoring");

        let monitored = mon_repo
            .get_monitored_workspace_ids()
            .await
            .expect("Failed to get monitored");
        assert_eq!(monitored.len(), 1);
        assert_eq!(monitored[0], ws2);
    }
}
