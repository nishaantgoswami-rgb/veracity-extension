//! SQLite repository for topic storage.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use super::SqlitePool;
use crate::storage::traits::TopicRepository;
use crate::storage::types::Topic;
use crate::CoreResult;

/// SQLite-backed topic repository.
#[derive(Clone)]
pub struct SqliteTopicRepository {
    pool: SqlitePool,
}

impl SqliteTopicRepository {
    /// Create a new repository with the given connection pool.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Create a new topic.
    pub async fn create(&self, topic: &Topic) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO topics (id, name, query, description, icon, is_active, last_refreshed, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(topic.id.to_string())
        .bind(&topic.name)
        .bind(&topic.query)
        .bind(&topic.description)
        .bind(&topic.icon)
        .bind(topic.is_active)
        .bind(topic.last_refreshed.map(|dt| dt.to_rfc3339()))
        .bind(topic.created_at.to_rfc3339())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to create topic: {e}")))?;

        Ok(())
    }

    /// Get all active topics.
    pub async fn get_all(&self) -> CoreResult<Vec<Topic>> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, query, description, icon, is_active, last_refreshed, created_at
            FROM topics
            WHERE is_active = 1
            ORDER BY created_at DESC
            "#,
        )
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to fetch topics: {e}")))?;

        let topics = rows
            .into_iter()
            .filter_map(|row| self.row_to_topic(row).ok())
            .collect();

        Ok(topics)
    }

    /// Get a topic by ID.
    pub async fn get_by_id(&self, id: Uuid) -> CoreResult<Option<Topic>> {
        let row = sqlx::query(
            r#"
            SELECT id, name, query, description, icon, is_active, last_refreshed, created_at
            FROM topics
            WHERE id = ?
            "#,
        )
        .bind(id.to_string())
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to fetch topic: {e}")))?;

        match row {
            Some(row) => Ok(Some(self.row_to_topic(row)?)),
            None => Ok(None),
        }
    }

    /// Get a topic by name (case-insensitive).
    pub async fn find_by_name_internal(&self, name: &str) -> CoreResult<Option<Topic>> {
        let row = sqlx::query(
            r#"
            SELECT id, name, query, description, icon, is_active, last_refreshed, created_at
            FROM topics
            WHERE LOWER(name) = LOWER(?)
            "#,
        )
        .bind(name)
        .fetch_optional(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to fetch topic by name: {e}")))?;

        match row {
            Some(row) => Ok(Some(self.row_to_topic(row)?)),
            None => Ok(None),
        }
    }

    /// Delete a topic by ID (soft delete - sets is_active to false).
    pub async fn delete_topic(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query(
            r#"
            UPDATE topics SET is_active = 0 WHERE id = ?
            "#,
        )
        .bind(id.to_string())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to delete topic: {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    /// Update last_refreshed timestamp.
    pub async fn update_last_refreshed(&self, id: Uuid) -> CoreResult<()> {
        sqlx::query(
            r#"
            UPDATE topics SET last_refreshed = ? WHERE id = ?
            "#,
        )
        .bind(Utc::now().to_rfc3339())
        .bind(id.to_string())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update topic: {e}")))?;

        Ok(())
    }

    /// Count active topics.
    pub async fn count_topics(&self) -> CoreResult<i64> {
        let row = sqlx::query("SELECT COUNT(*) as count FROM topics WHERE is_active = 1")
            .fetch_one(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to count topics: {e}")))?;

        Ok(row.get::<i64, _>("count"))
    }

    /// Convert a database row to a Topic.
    fn row_to_topic(&self, row: sqlx::sqlite::SqliteRow) -> CoreResult<Topic> {
        let id: String = row.get("id");
        let id = Uuid::parse_str(&id)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid topic ID: {e}")))?;

        let last_refreshed: Option<String> = row.get("last_refreshed");
        let last_refreshed = last_refreshed
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(|dt| dt.with_timezone(&Utc));

        let created_at: String = row.get("created_at");
        let created_at = DateTime::parse_from_rfc3339(&created_at)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        Ok(Topic {
            id,
            user_id: None,
            name: row.get("name"),
            query: row.get("query"),
            description: row.get("description"),
            icon: row.get("icon"),
            is_active: row.get::<i32, _>("is_active") == 1,
            last_refreshed,
            created_at,
        })
    }
}

#[async_trait]
impl TopicRepository for SqliteTopicRepository {
    async fn save(&self, topic: &Topic) -> CoreResult<()> {
        self.create(topic).await
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Topic>> {
        self.get_by_id(id).await
    }

    async fn find_by_name(&self, name: &str) -> CoreResult<Option<Topic>> {
        self.find_by_name_internal(name).await
    }

    async fn find_active(&self) -> CoreResult<Vec<Topic>> {
        self.get_all().await
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        self.delete_topic(id).await
    }

    async fn mark_refreshed(&self, id: Uuid) -> CoreResult<()> {
        self.update_last_refreshed(id).await
    }

    async fn count(&self) -> CoreResult<usize> {
        let count = self.count_topics().await?;
        Ok(count as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_topic_crud() {
        let pool = SqlitePool::in_memory().await.unwrap();
        let repo = SqliteTopicRepository::new(pool);

        // Create
        let topic = Topic::new("Climate Change", "climate change global warming");
        repo.create(&topic).await.unwrap();

        // Read
        let fetched = repo.find_by_id(topic.id).await.unwrap();
        assert!(fetched.is_some());
        let fetched = fetched.unwrap();
        assert_eq!(fetched.name, "Climate Change");
        assert_eq!(fetched.query, "climate change global warming");

        // Get by name
        let by_name = repo.find_by_name_internal("climate change").await.unwrap();
        assert!(by_name.is_some());

        // Count
        let count = repo.count_topics().await.unwrap();
        assert_eq!(count, 1);

        // Delete
        let deleted = repo.delete_topic(topic.id).await.unwrap();
        assert!(deleted);

        // Verify deleted (soft delete)
        let count = repo.count_topics().await.unwrap();
        assert_eq!(count, 0);
    }
}
