//! PostgreSQL implementation of the WorkspaceRepository trait.

use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::WorkspaceRepository;
use crate::storage::types::Workspace;
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed workspace repository.
pub struct PgWorkspaceRepository {
    pool: PgPool,
}

impl PgWorkspaceRepository {
    /// Create a new PostgreSQL workspace repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl WorkspaceRepository for PgWorkspaceRepository {
    async fn save(&self, workspace: &Workspace) -> CoreResult<()> {
        let topics_json = serde_json::to_value(&workspace.topics)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize topics: {e}")))?;

        sqlx::query(
            r#"
            INSERT INTO workspaces (
                id, user_id, name, description, topics,
                session_count, created_at, updated_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(workspace.id)
        .bind(workspace.user_id)
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(workspace.created_at)
        .bind(workspace.updated_at)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save workspace: {e}")))?;

        Ok(())
    }

    async fn update(&self, workspace: &Workspace) -> CoreResult<()> {
        let topics_json = serde_json::to_value(&workspace.topics)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize topics: {e}")))?;

        sqlx::query(
            r#"
            UPDATE workspaces SET
                user_id = $1, name = $2, description = $3, topics = $4,
                session_count = $5, updated_at = $6
            WHERE id = $7
            "#,
        )
        .bind(workspace.user_id)
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(workspace.updated_at)
        .bind(workspace.id)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update workspace: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Workspace>> {
        let row = sqlx::query("SELECT * FROM workspaces WHERE id = $1")
            .bind(id)
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find workspace: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_workspace(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_all(&self, user_id: Option<Uuid>) -> CoreResult<Vec<Workspace>> {
        let rows = match user_id {
            Some(uid) => {
                sqlx::query(
                    "SELECT * FROM workspaces WHERE user_id = $1 ORDER BY updated_at DESC",
                )
                .bind(uid)
                .fetch_all(self.pool.pool())
                .await
            }
            None => {
                sqlx::query("SELECT * FROM workspaces ORDER BY updated_at DESC")
                    .fetch_all(self.pool.pool())
                    .await
            }
        }
        .map_err(|e| crate::CoreError::Storage(format!("Failed to list workspaces: {e}")))?;

        rows.iter().map(row_to_workspace).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM workspaces WHERE id = $1")
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to delete workspace: {e}")))?;

        Ok(result.rows_affected() > 0)
    }
}

/// Convert a PostgreSQL row to a Workspace.
fn row_to_workspace(row: &sqlx::postgres::PgRow) -> CoreResult<Workspace> {
    let topics_json: serde_json::Value = row.get("topics");
    let topics: Vec<String> = serde_json::from_value(topics_json).unwrap_or_default();

    Ok(Workspace {
        id: row.get("id"),
        user_id: row.get("user_id"),
        name: row.get("name"),
        description: row.get("description"),
        topics,
        session_count: row.get("session_count"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    })
}
