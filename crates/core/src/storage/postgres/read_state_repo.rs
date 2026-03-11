//! PostgreSQL implementation of the ReadStateRepository trait.

use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::ReadStateRepository;
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed read-state repository.
///
/// When `user_id` is `None` (single-user desktop mode) a sentinel UUID
/// (`00000000-0000-0000-0000-000000000000`) is used as a placeholder so the
/// composite primary key `(article_id, user_id)` remains non-null.
pub struct PgReadStateRepository {
    pool: PgPool,
}

impl PgReadStateRepository {
    /// Create a new PostgreSQL read-state repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Sentinel UUID representing the anonymous/single-user identity.
const ANON_USER: Uuid = Uuid::nil();

#[async_trait]
impl ReadStateRepository for PgReadStateRepository {
    async fn mark_read(&self, article_id: Uuid, user_id: Option<Uuid>) -> CoreResult<bool> {
        let uid = user_id.unwrap_or(ANON_USER);

        let result = sqlx::query(
            r#"
            INSERT INTO read_articles (article_id, user_id, read_at)
            VALUES ($1, $2, NOW())
            ON CONFLICT (article_id, user_id) DO NOTHING
            "#,
        )
        .bind(article_id)
        .bind(uid)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to mark article read: {e}")))?;

        // rows_affected == 1 means newly inserted; 0 means already existed
        Ok(result.rows_affected() > 0)
    }

    async fn mark_unread(&self, article_id: Uuid, user_id: Option<Uuid>) -> CoreResult<bool> {
        let uid = user_id.unwrap_or(ANON_USER);

        let result =
            sqlx::query("DELETE FROM read_articles WHERE article_id = $1 AND user_id = $2")
                .bind(article_id)
                .bind(uid)
                .execute(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!("Failed to mark article unread: {e}"))
                })?;

        Ok(result.rows_affected() > 0)
    }

    async fn get_read_ids(&self, user_id: Option<Uuid>, limit: usize) -> CoreResult<Vec<Uuid>> {
        let uid = user_id.unwrap_or(ANON_USER);

        let rows = sqlx::query(
            "SELECT article_id FROM read_articles WHERE user_id = $1 ORDER BY read_at DESC LIMIT $2",
        )
        .bind(uid)
        .bind(limit as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to get read IDs: {e}")))?;

        let ids = rows
            .iter()
            .map(|row| row.get::<Uuid, _>("article_id"))
            .collect();

        Ok(ids)
    }

    async fn clear_history(&self, user_id: Option<Uuid>) -> CoreResult<usize> {
        let uid = user_id.unwrap_or(ANON_USER);

        let result = sqlx::query("DELETE FROM read_articles WHERE user_id = $1")
            .bind(uid)
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to clear read history: {e}")))?;

        Ok(result.rows_affected() as usize)
    }
}
