//! SQLite implementation of the WorkspaceRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::WorkspaceRepository;
use crate::storage::types::Workspace;
use crate::CoreResult;

use super::connection::SqlitePool;

/// SQLite-backed workspace repository.
pub struct SqliteWorkspaceRepository {
    pool: SqlitePool,
}

impl SqliteWorkspaceRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl WorkspaceRepository for SqliteWorkspaceRepository {
    async fn save(&self, workspace: &Workspace) -> CoreResult<()> {
        let topics_json = serde_json::to_string(&workspace.topics)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize topics: {e}")))?;

        sqlx::query(
            r#"
            INSERT INTO workspaces (id, name, description, topics, session_count, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(workspace.id.to_string())
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(workspace.created_at.to_rfc3339())
        .bind(workspace.updated_at.to_rfc3339())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save workspace: {e}")))?;

        Ok(())
    }

    async fn update(&self, workspace: &Workspace) -> CoreResult<()> {
        let topics_json = serde_json::to_string(&workspace.topics)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize topics: {e}")))?;

        sqlx::query(
            r#"
            UPDATE workspaces SET
                name = ?, description = ?, topics = ?, session_count = ?, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(workspace.updated_at.to_rfc3339())
        .bind(workspace.id.to_string())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update workspace: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Workspace>> {
        let row = sqlx::query("SELECT * FROM workspaces WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find workspace: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_workspace(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_all(&self, _user_id: Option<Uuid>) -> CoreResult<Vec<Workspace>> {
        // SQLite is single-user; user_id is ignored
        let rows = sqlx::query("SELECT * FROM workspaces ORDER BY updated_at DESC")
            .fetch_all(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to list workspaces: {e}")))?;

        rows.iter().map(row_to_workspace).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM workspaces WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to delete workspace: {e}")))?;

        Ok(result.rows_affected() > 0)
    }
}

fn row_to_workspace(row: &sqlx::sqlite::SqliteRow) -> CoreResult<Workspace> {
    let id_str: String = row.get("id");
    let topics_json: String = row.get("topics");
    let created_at_str: String = row.get("created_at");
    let updated_at_str: String = row.get("updated_at");

    let topics: Vec<String> = serde_json::from_str(&topics_json).unwrap_or_default();

    let created_at = DateTime::parse_from_rfc3339(&created_at_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    let updated_at = DateTime::parse_from_rfc3339(&updated_at_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    Ok(Workspace {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?,
        user_id: None,
        name: row.get("name"),
        description: row.get("description"),
        topics,
        session_count: row.get("session_count"),
        created_at,
        updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup() -> (SqlitePool, SqliteWorkspaceRepository) {
        let pool = SqlitePool::in_memory().await.expect("Failed to create pool");
        let repo = SqliteWorkspaceRepository::new(pool.clone());
        (pool, repo)
    }

    #[tokio::test]
    async fn test_save_and_find_workspace() {
        let (_pool, repo) = setup().await;

        let ws = Workspace::new("Test Investigation", Some("About X".to_string()));
        repo.save(&ws).await.expect("Failed to save workspace");

        let found = repo
            .find_by_id(ws.id)
            .await
            .expect("Failed to find")
            .expect("Not found");

        assert_eq!(found.name, "Test Investigation");
        assert_eq!(found.description, Some("About X".to_string()));
    }

    #[tokio::test]
    async fn test_update_workspace() {
        let (_pool, repo) = setup().await;

        let mut ws = Workspace::new("Original", None);
        repo.save(&ws).await.unwrap();

        ws.name = "Updated".to_string();
        ws.updated_at = Utc::now();
        repo.update(&ws).await.unwrap();

        let found = repo.find_by_id(ws.id).await.unwrap().unwrap();
        assert_eq!(found.name, "Updated");
    }

    #[tokio::test]
    async fn test_delete_workspace() {
        let (_pool, repo) = setup().await;

        let ws = Workspace::new("To Delete", None);
        repo.save(&ws).await.unwrap();

        assert!(repo.delete(ws.id).await.unwrap());
        assert!(repo.find_by_id(ws.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn test_find_all_workspaces() {
        let (_pool, repo) = setup().await;

        for i in 0..3 {
            let ws = Workspace::new(format!("WS {i}"), None);
            repo.save(&ws).await.unwrap();
        }

        let all = repo.find_all(None).await.unwrap();
        assert_eq!(all.len(), 3);
    }
}
