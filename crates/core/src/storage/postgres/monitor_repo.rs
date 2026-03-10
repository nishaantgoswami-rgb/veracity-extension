//! PostgreSQL implementation of the MonitorRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::MonitorRepository;
use crate::storage::types::WorkspaceUpdate;
use crate::CoreResult;

use super::connection::PgPool;

pub struct PgMonitorRepository {
    pool: PgPool,
}

impl PgMonitorRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl MonitorRepository for PgMonitorRepository {
    async fn save_update(&self, update: &WorkspaceUpdate) -> CoreResult<()> {
        sqlx::query(
            r#"INSERT INTO workspace_updates (id, workspace_id, source_url, title, summary, detected_at, acknowledged)
               VALUES ($1, $2, $3, $4, $5, $6, $7)"#,
        )
        .bind(update.id)
        .bind(update.workspace_id)
        .bind(&update.source_url)
        .bind(&update.title)
        .bind(&update.summary)
        .bind(update.detected_at)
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
        let rows = if include_acknowledged {
            sqlx::query(
                "SELECT * FROM workspace_updates WHERE workspace_id = $1 ORDER BY detected_at DESC",
            )
            .bind(workspace_id)
            .fetch_all(self.pool.pool())
            .await
        } else {
            sqlx::query(
                "SELECT * FROM workspace_updates WHERE workspace_id = $1 AND acknowledged = FALSE ORDER BY detected_at DESC",
            )
            .bind(workspace_id)
            .fetch_all(self.pool.pool())
            .await
        }
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to get workspace updates: {e}"))
        })?;

        Ok(rows
            .iter()
            .map(|row| WorkspaceUpdate {
                id: row.get("id"),
                workspace_id: row.get("workspace_id"),
                source_url: row.get("source_url"),
                title: row.get("title"),
                summary: row.get("summary"),
                detected_at: row.get::<DateTime<Utc>, _>("detected_at"),
                acknowledged: row.get("acknowledged"),
            })
            .collect())
    }

    async fn count_unacknowledged(&self) -> CoreResult<usize> {
        let row = sqlx::query(
            "SELECT COUNT(*) as count FROM workspace_updates WHERE acknowledged = FALSE",
        )
        .fetch_one(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to count updates: {e}")))?;
        let count: i64 = row.get("count");
        Ok(count as usize)
    }

    async fn acknowledge(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query(
            "UPDATE workspace_updates SET acknowledged = TRUE WHERE id = $1",
        )
        .bind(id)
        .execute(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to acknowledge update: {e}"))
        })?;
        Ok(result.rows_affected() > 0)
    }

    async fn acknowledge_all(&self, workspace_id: Uuid) -> CoreResult<usize> {
        let result = sqlx::query(
            "UPDATE workspace_updates SET acknowledged = TRUE WHERE workspace_id = $1 AND acknowledged = FALSE",
        )
        .bind(workspace_id)
        .execute(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to acknowledge updates: {e}"))
        })?;
        Ok(result.rows_affected() as usize)
    }

    async fn get_monitored_workspace_ids(&self) -> CoreResult<Vec<Uuid>> {
        let rows =
            sqlx::query("SELECT id FROM workspaces WHERE monitoring_enabled = TRUE")
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!(
                        "Failed to get monitored workspaces: {e}"
                    ))
                })?;
        Ok(rows.iter().map(|row| row.get("id")).collect())
    }

    async fn toggle_monitoring(&self, workspace_id: Uuid, enabled: bool) -> CoreResult<()> {
        sqlx::query("UPDATE workspaces SET monitoring_enabled = $1 WHERE id = $2")
            .bind(enabled)
            .bind(workspace_id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to toggle monitoring: {e}"))
            })?;
        Ok(())
    }
}
