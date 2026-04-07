//! PostgreSQL implementation of the WorkspaceRepository trait.

use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::WorkspaceRepository;
use crate::storage::types::{Workspace, WorkspaceNote, WorkspaceSource};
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
                session_count, template, workspace_type, status, monitoring_enabled,
                engine_status, last_reviewed_at, created_at, updated_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
            "#,
        )
        .bind(workspace.id)
        .bind(workspace.user_id)
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(&workspace.template)
        .bind(&workspace.workspace_type)
        .bind(&workspace.status)
        .bind(workspace.monitoring_enabled)
        .bind(&workspace.engine_status)
        .bind(workspace.last_reviewed_at)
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
                session_count = $5, template = $6, workspace_type = $7, status = $8,
                monitoring_enabled = $9, engine_status = $10, last_reviewed_at = $11,
                updated_at = $12
            WHERE id = $13
            "#,
        )
        .bind(workspace.user_id)
        .bind(&workspace.name)
        .bind(&workspace.description)
        .bind(&topics_json)
        .bind(workspace.session_count)
        .bind(&workspace.template)
        .bind(&workspace.workspace_type)
        .bind(&workspace.status)
        .bind(workspace.monitoring_enabled)
        .bind(&workspace.engine_status)
        .bind(workspace.last_reviewed_at)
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
                sqlx::query("SELECT * FROM workspaces WHERE user_id = $1 ORDER BY updated_at DESC")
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
        let ws_uuid = Uuid::parse_str(workspace_id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?;

        let row = sqlx::query(
            r#"
            INSERT INTO workspace_sources (workspace_id, url, title, source_type)
            VALUES ($1, $2, $3, $4)
            RETURNING id, workspace_id, url, title, source_type, added_at
            "#,
        )
        .bind(ws_uuid)
        .bind(url)
        .bind(title)
        .bind(source_type)
        .fetch_one(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to add workspace source: {e}")))?;

        let id: Uuid = row.get("id");
        let ws_id: Uuid = row.get("workspace_id");
        let added_at: chrono::DateTime<chrono::Utc> = row.get("added_at");

        Ok(WorkspaceSource {
            id: id.to_string(),
            workspace_id: ws_id.to_string(),
            url: row.get("url"),
            title: row.get("title"),
            source_type: row.get("source_type"),
            added_at: added_at.to_rfc3339(),
        })
    }

    async fn get_sources(&self, workspace_id: &str) -> CoreResult<Vec<WorkspaceSource>> {
        let ws_uuid = Uuid::parse_str(workspace_id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?;

        let rows = sqlx::query(
            "SELECT * FROM workspace_sources WHERE workspace_id = $1 ORDER BY added_at DESC",
        )
        .bind(ws_uuid)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to get workspace sources: {e}")))?;

        Ok(rows
            .iter()
            .map(|row| {
                let id: Uuid = row.get("id");
                let ws_id: Uuid = row.get("workspace_id");
                let added_at: chrono::DateTime<chrono::Utc> = row.get("added_at");
                WorkspaceSource {
                    id: id.to_string(),
                    workspace_id: ws_id.to_string(),
                    url: row.get("url"),
                    title: row.get("title"),
                    source_type: row.get("source_type"),
                    added_at: added_at.to_rfc3339(),
                }
            })
            .collect())
    }

    async fn add_note(
        &self,
        workspace_id: &str,
        content: &str,
        note_type: Option<&str>,
    ) -> CoreResult<WorkspaceNote> {
        let ws_uuid = Uuid::parse_str(workspace_id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?;

        let row = sqlx::query(
            r#"
            INSERT INTO workspace_notes (workspace_id, content, note_type)
            VALUES ($1, $2, $3)
            RETURNING id, workspace_id, content, note_type, created_at, updated_at
            "#,
        )
        .bind(ws_uuid)
        .bind(content)
        .bind(note_type)
        .fetch_one(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to add workspace note: {e}")))?;

        let id: Uuid = row.get("id");
        let ws_id: Uuid = row.get("workspace_id");
        let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");
        let updated_at: chrono::DateTime<chrono::Utc> = row.get("updated_at");

        Ok(WorkspaceNote {
            id: id.to_string(),
            workspace_id: ws_id.to_string(),
            content: row.get("content"),
            note_type: row.get("note_type"),
            created_at: created_at.to_rfc3339(),
            updated_at: updated_at.to_rfc3339(),
        })
    }

    async fn get_notes(&self, workspace_id: &str) -> CoreResult<Vec<WorkspaceNote>> {
        let ws_uuid = Uuid::parse_str(workspace_id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid workspace UUID: {e}")))?;

        let rows = sqlx::query(
            "SELECT * FROM workspace_notes WHERE workspace_id = $1 ORDER BY created_at DESC",
        )
        .bind(ws_uuid)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to get workspace notes: {e}")))?;

        Ok(rows
            .iter()
            .map(|row| {
                let id: Uuid = row.get("id");
                let ws_id: Uuid = row.get("workspace_id");
                let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");
                let updated_at: chrono::DateTime<chrono::Utc> = row.get("updated_at");
                WorkspaceNote {
                    id: id.to_string(),
                    workspace_id: ws_id.to_string(),
                    content: row.get("content"),
                    note_type: row.get("note_type"),
                    created_at: created_at.to_rfc3339(),
                    updated_at: updated_at.to_rfc3339(),
                }
            })
            .collect())
    }
}

/// Convert a PostgreSQL row to a Workspace.
fn row_to_workspace(row: &sqlx::postgres::PgRow) -> CoreResult<Workspace> {
    let topics_json: serde_json::Value = row.get("topics");
    let topics: Vec<String> = serde_json::from_value(topics_json).unwrap_or_default();

    // Handle workspace_type with backward compatibility
    let workspace_type: String = row.try_get("workspace_type").unwrap_or_else(|_| "research".to_string());

    Ok(Workspace {
        id: row.get("id"),
        user_id: row.get("user_id"),
        name: row.get("name"),
        description: row.get("description"),
        topics,
        session_count: row.get("session_count"),
        template: row.get("template"),
        workspace_type,
        status: row.get("status"),
        monitoring_enabled: row.get("monitoring_enabled"),
        engine_status: row.get("engine_status"),
        last_reviewed_at: row.get("last_reviewed_at"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    })
}
