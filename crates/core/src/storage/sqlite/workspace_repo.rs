//! SQLite implementation of the WorkspaceRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::WorkspaceRepository;
use crate::storage::types::{Workspace, WorkspaceNote, WorkspaceSource};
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
            INSERT INTO workspaces (id, name, description, topics, session_count, template, workspace_type, status, monitoring_enabled, engine_status, last_reviewed_at, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(workspace.id.to_string())
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(&workspace.template)
        .bind(&workspace.workspace_type)
        .bind(&workspace.status)
        .bind(workspace.monitoring_enabled as i32)
        .bind(&workspace.engine_status)
        .bind(workspace.last_reviewed_at.map(|dt| dt.to_rfc3339()))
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
                name = ?, description = ?, topics = ?, session_count = ?,
                template = ?, workspace_type = ?, status = ?, monitoring_enabled = ?,
                engine_status = ?, last_reviewed_at = ?, updated_at = ?
            WHERE id = ?
            "#,
        )
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(&workspace.template)
        .bind(&workspace.workspace_type)
        .bind(&workspace.status)
        .bind(workspace.monitoring_enabled as i32)
        .bind(&workspace.engine_status)
        .bind(workspace.last_reviewed_at.map(|dt| dt.to_rfc3339()))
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

    async fn get_by_id(&self, id: &str) -> CoreResult<Option<Workspace>> {
        let uuid = Uuid::parse_str(id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?;
        self.find_by_id(uuid).await
    }

    async fn add_source(
        &self,
        workspace_id: &str,
        url: &str,
        title: Option<&str>,
        source_type: Option<&str>,
    ) -> CoreResult<WorkspaceSource> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO workspace_sources (id, workspace_id, url, title, source_type, added_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(workspace_id)
        .bind(url)
        .bind(title)
        .bind(source_type)
        .bind(&now)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to add workspace source: {e}")))?;

        Ok(WorkspaceSource {
            id,
            workspace_id: workspace_id.to_string(),
            url: url.to_string(),
            title: title.map(|s| s.to_string()),
            source_type: source_type.map(|s| s.to_string()),
            added_at: now,
        })
    }

    async fn get_sources(&self, workspace_id: &str) -> CoreResult<Vec<WorkspaceSource>> {
        let rows = sqlx::query(
            "SELECT * FROM workspace_sources WHERE workspace_id = ? ORDER BY added_at DESC",
        )
        .bind(workspace_id)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to get workspace sources: {e}")))?;

        Ok(rows
            .iter()
            .map(|row| WorkspaceSource {
                id: row.get("id"),
                workspace_id: row.get("workspace_id"),
                url: row.get("url"),
                title: row.get("title"),
                source_type: row.get("source_type"),
                added_at: row.get("added_at"),
            })
            .collect())
    }

    async fn add_note(
        &self,
        workspace_id: &str,
        content: &str,
        note_type: Option<&str>,
    ) -> CoreResult<WorkspaceNote> {
        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

        sqlx::query(
            r#"
            INSERT INTO workspace_notes (id, workspace_id, content, note_type, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(&id)
        .bind(workspace_id)
        .bind(content)
        .bind(note_type)
        .bind(&now)
        .bind(&now)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to add workspace note: {e}")))?;

        Ok(WorkspaceNote {
            id,
            workspace_id: workspace_id.to_string(),
            content: content.to_string(),
            note_type: note_type.map(|s| s.to_string()),
            created_at: now.clone(),
            updated_at: now,
        })
    }

    async fn get_notes(&self, workspace_id: &str) -> CoreResult<Vec<WorkspaceNote>> {
        let rows = sqlx::query(
            "SELECT * FROM workspace_notes WHERE workspace_id = ? ORDER BY created_at DESC",
        )
        .bind(workspace_id)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to get workspace notes: {e}")))?;

        Ok(rows
            .iter()
            .map(|row| WorkspaceNote {
                id: row.get("id"),
                workspace_id: row.get("workspace_id"),
                content: row.get("content"),
                note_type: row.get("note_type"),
                created_at: row.get("created_at"),
                updated_at: row.get("updated_at"),
            })
            .collect())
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

    // Handle nullable/default fields for backward compatibility
    let template: Option<String> = row.try_get("template").unwrap_or(None);
    let workspace_type: String = row
        .try_get("workspace_type")
        .unwrap_or_else(|_| "research".to_string());
    let status: String = row
        .try_get("status")
        .unwrap_or_else(|_| "active".to_string());
    let monitoring_enabled_int: i32 = row.try_get("monitoring_enabled").unwrap_or(0);
    let engine_status: Option<String> = row.try_get("engine_status").unwrap_or(None);
    let last_reviewed_at_str: Option<String> = row.try_get("last_reviewed_at").ok().flatten();
    let last_reviewed_at = last_reviewed_at_str.and_then(|s| {
        DateTime::parse_from_rfc3339(&s)
            .map(|dt| dt.with_timezone(&Utc))
            .ok()
    });

    Ok(Workspace {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?,
        user_id: None,
        name: row.get("name"),
        description: row.get("description"),
        topics,
        session_count: row.get("session_count"),
        template,
        workspace_type,
        status,
        monitoring_enabled: monitoring_enabled_int != 0,
        engine_status,
        last_reviewed_at,
        created_at,
        updated_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup() -> (SqlitePool, SqliteWorkspaceRepository) {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create pool");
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
        assert_eq!(found.status, "active");
        assert!(!found.monitoring_enabled);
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

    #[tokio::test]
    async fn test_get_by_id() {
        let (_pool, repo) = setup().await;

        let ws = Workspace::new("By String ID", None);
        repo.save(&ws).await.unwrap();

        let found = repo.get_by_id(&ws.id.to_string()).await.unwrap().unwrap();
        assert_eq!(found.name, "By String ID");
    }

    #[tokio::test]
    async fn test_add_and_get_sources() {
        let (_pool, repo) = setup().await;

        let ws = Workspace::new("Source Test", None);
        repo.save(&ws).await.unwrap();

        let ws_id = ws.id.to_string();
        let source = repo
            .add_source(&ws_id, "https://example.com", Some("Example"), Some("web"))
            .await
            .unwrap();

        assert_eq!(source.url, "https://example.com");
        assert_eq!(source.title, Some("Example".to_string()));

        let sources = repo.get_sources(&ws_id).await.unwrap();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].url, "https://example.com");
    }

    #[tokio::test]
    async fn test_add_and_get_notes() {
        let (_pool, repo) = setup().await;

        let ws = Workspace::new("Note Test", None);
        repo.save(&ws).await.unwrap();

        let ws_id = ws.id.to_string();
        let note = repo
            .add_note(&ws_id, "Important finding", Some("observation"))
            .await
            .unwrap();

        assert_eq!(note.content, "Important finding");
        assert_eq!(note.note_type, Some("observation".to_string()));

        let notes = repo.get_notes(&ws_id).await.unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].content, "Important finding");
    }
}
