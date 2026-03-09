//! PostgreSQL implementation of the TopicRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::TopicRepository;
use crate::storage::types::Topic;
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed topic repository.
pub struct PgTopicRepository {
    pool: PgPool,
}

impl PgTopicRepository {
    /// Create a new PostgreSQL topic repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TopicRepository for PgTopicRepository {
    async fn save(&self, topic: &Topic) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO topics (
                id, user_id, name, query, description, icon,
                is_active, last_refreshed, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(topic.id)
        .bind(topic.user_id)
        .bind(&topic.name)
        .bind(&topic.query)
        .bind(&topic.description)
        .bind(&topic.icon)
        .bind(topic.is_active)
        .bind(topic.last_refreshed)
        .bind(topic.created_at)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save topic: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Topic>> {
        let row = sqlx::query("SELECT * FROM topics WHERE id = $1")
            .bind(id)
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find topic: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_topic(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_name(&self, name: &str) -> CoreResult<Option<Topic>> {
        let row = sqlx::query("SELECT * FROM topics WHERE LOWER(name) = LOWER($1)")
            .bind(name)
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to find topic by name: {e}"))
            })?;

        match row {
            Some(row) => Ok(Some(row_to_topic(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_active(&self) -> CoreResult<Vec<Topic>> {
        let rows =
            sqlx::query("SELECT * FROM topics WHERE is_active = TRUE ORDER BY created_at DESC")
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!("Failed to find active topics: {e}"))
                })?;

        rows.iter().map(row_to_topic).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        // Soft delete: set is_active = false
        let result = sqlx::query("UPDATE topics SET is_active = FALSE WHERE id = $1")
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to delete topic: {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    async fn mark_refreshed(&self, id: Uuid) -> CoreResult<()> {
        sqlx::query("UPDATE topics SET last_refreshed = $1 WHERE id = $2")
            .bind(Utc::now())
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to mark topic refreshed: {e}"))
            })?;

        Ok(())
    }

    async fn count(&self) -> CoreResult<usize> {
        let row = sqlx::query("SELECT COUNT(*) AS count FROM topics WHERE is_active = TRUE")
            .fetch_one(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to count topics: {e}")))?;

        let count: i64 = row.get("count");
        Ok(count as usize)
    }
}

/// Convert a PostgreSQL row to a Topic.
fn row_to_topic(row: &sqlx::postgres::PgRow) -> CoreResult<Topic> {
    Ok(Topic {
        id: row.get("id"),
        user_id: row.get("user_id"),
        name: row.get("name"),
        query: row.get("query"),
        description: row.get("description"),
        icon: row.get("icon"),
        is_active: row.get("is_active"),
        last_refreshed: row.get::<Option<DateTime<Utc>>, _>("last_refreshed"),
        created_at: row.get("created_at"),
    })
}
