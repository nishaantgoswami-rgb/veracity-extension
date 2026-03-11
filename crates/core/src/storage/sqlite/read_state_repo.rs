//! SQLite implementation of the ReadStateRepository trait.

use async_trait::async_trait;
use uuid::Uuid;

use crate::storage::traits::ReadStateRepository;
use crate::CoreResult;

use super::connection::SqlitePool;

/// SQLite-backed read-state repository.
pub struct SqliteReadStateRepository {
    pool: SqlitePool,
}

impl SqliteReadStateRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ReadStateRepository for SqliteReadStateRepository {
    async fn mark_read(&self, article_id: Uuid, _user_id: Option<Uuid>) -> CoreResult<bool> {
        // SQLite is single-user; user_id is ignored
        sqlx::query(
            "INSERT OR REPLACE INTO read_articles (article_id, read_at) VALUES (?, datetime('now'))",
        )
        .bind(article_id.to_string())
        .execute(self.pool.pool())
        .await
        .map(|_| true)
        .map_err(|e| crate::CoreError::Storage(format!("Failed to mark article read: {e}")))
    }

    async fn mark_unread(&self, article_id: Uuid, _user_id: Option<Uuid>) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM read_articles WHERE article_id = ?")
            .bind(article_id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to mark article unread: {e}"))
            })?;

        Ok(result.rows_affected() > 0)
    }

    async fn get_read_ids(&self, _user_id: Option<Uuid>, limit: usize) -> CoreResult<Vec<Uuid>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT article_id FROM read_articles ORDER BY read_at DESC LIMIT ?")
                .bind(limit as i64)
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| crate::CoreError::Storage(format!("Failed to get read IDs: {e}")))?;

        rows.into_iter()
            .map(|(id,)| {
                Uuid::parse_str(&id)
                    .map_err(|e| crate::CoreError::Storage(format!("Invalid article UUID: {e}")))
            })
            .collect()
    }

    async fn clear_history(&self, _user_id: Option<Uuid>) -> CoreResult<usize> {
        let result = sqlx::query("DELETE FROM read_articles")
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to clear read history: {e}")))?;

        Ok(result.rows_affected() as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup() -> (SqlitePool, SqliteReadStateRepository) {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create pool");
        let repo = SqliteReadStateRepository::new(pool.clone());
        (pool, repo)
    }

    #[tokio::test]
    async fn test_mark_read_and_unread() {
        let (_pool, repo) = setup().await;
        let article_id = Uuid::new_v4();

        assert!(repo.mark_read(article_id, None).await.unwrap());

        let ids = repo.get_read_ids(None, 10).await.unwrap();
        assert!(ids.contains(&article_id));

        assert!(repo.mark_unread(article_id, None).await.unwrap());
        let ids = repo.get_read_ids(None, 10).await.unwrap();
        assert!(!ids.contains(&article_id));
    }

    #[tokio::test]
    async fn test_clear_history() {
        let (_pool, repo) = setup().await;

        for _ in 0..5 {
            repo.mark_read(Uuid::new_v4(), None).await.unwrap();
        }

        let cleared = repo.clear_history(None).await.unwrap();
        assert_eq!(cleared, 5);
        assert!(repo.get_read_ids(None, 100).await.unwrap().is_empty());
    }
}
