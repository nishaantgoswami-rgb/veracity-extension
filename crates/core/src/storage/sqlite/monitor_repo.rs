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

        rows.iter().map(|row| row_to_update(row)).collect()
    }

    async fn count_unacknowledged(&self) -> CoreResult<usize> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count FROM workspace_updates WHERE acknowledged = 0",
        )
        .fetch_one(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to count updates: {e}")))?;
        let count: i64 = row.get("count");
        Ok(count as usize)
    }

    async fn acknowledge(&self, id: Uuid) -> CoreResult<bool> {
        let result =
            sqlx::query("UPDATE workspace_updates SET acknowledged = 1 WHERE id = ?")
                .bind(id.to_string())
                .execute(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!("Failed to acknowledge update: {e}"))
                })?;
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
        let rows =
            sqlx::query("SELECT id FROM workspaces WHERE monitoring_enabled = 1")
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!(
                        "Failed to get monitored workspaces: {e}"
                    ))
                })?;
        rows.iter()
            .map(|row| {
                let id_str: String = row.get("id");
                Uuid::parse_str(&id_str).map_err(|e| {
                    crate::CoreError::Storage(format!("Invalid workspace UUID: {e}"))
                })
            })
            .collect()
    }

    async fn toggle_monitoring(&self, workspace_id: Uuid, enabled: bool) -> CoreResult<()> {
        sqlx::query("UPDATE workspaces SET monitoring_enabled = ? WHERE id = ?")
            .bind(enabled)
            .bind(workspace_id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to toggle monitoring: {e}"))
            })?;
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
