//! PostgreSQL implementation of the ArticleRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use url::Url;
use uuid::Uuid;

use crate::storage::traits::ArticleRepository;
use crate::storage::types::Article;
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed article repository.
pub struct PgArticleRepository {
    pool: PgPool,
}

impl PgArticleRepository {
    /// Create a new PostgreSQL article repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ArticleRepository for PgArticleRepository {
    async fn save(&self, article: &Article) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO articles (
                id, user_id, url, title, text, raw_text, author,
                published_at, fetched_at, emotional_score,
                provenance_score, source_feed, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
            "#,
        )
        .bind(article.id)
        .bind(article.user_id)
        .bind(article.url.as_str())
        .bind(&article.title)
        .bind(&article.text)
        .bind(&article.raw_text)
        .bind(&article.author)
        .bind(article.published_at)
        .bind(article.fetched_at)
        .bind(article.emotional_score)
        .bind(article.provenance_score as i16)
        .bind(article.source_feed.as_ref().map(|u| u.as_str()))
        .bind(article.created_at)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save article: {e}")))?;

        Ok(())
    }

    async fn update(&self, article: &Article) -> CoreResult<()> {
        sqlx::query(
            r#"
            UPDATE articles SET
                user_id = $1, url = $2, title = $3, text = $4, raw_text = $5,
                author = $6, published_at = $7, fetched_at = $8,
                emotional_score = $9, provenance_score = $10, source_feed = $11,
                created_at = $12
            WHERE id = $13
            "#,
        )
        .bind(article.user_id)
        .bind(article.url.as_str())
        .bind(&article.title)
        .bind(&article.text)
        .bind(&article.raw_text)
        .bind(&article.author)
        .bind(article.published_at)
        .bind(article.fetched_at)
        .bind(article.emotional_score)
        .bind(article.provenance_score as i16)
        .bind(article.source_feed.as_ref().map(|u| u.as_str()))
        .bind(article.created_at)
        .bind(article.id)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update article: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Article>> {
        let row = sqlx::query("SELECT * FROM articles WHERE id = $1")
            .bind(id)
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find article: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_article(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_url(&self, url: &Url) -> CoreResult<Option<Article>> {
        let row = sqlx::query("SELECT * FROM articles WHERE url = $1")
            .bind(url.as_str())
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to find article by URL: {e}"))
            })?;

        match row {
            Some(row) => Ok(Some(row_to_article(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_all(
        &self,
        source_feed: Option<&Url>,
        limit: usize,
        offset: usize,
    ) -> CoreResult<Vec<Article>> {
        let rows = match source_feed {
            Some(feed) => {
                sqlx::query(
                    "SELECT * FROM articles WHERE source_feed = $1 ORDER BY fetched_at DESC LIMIT $2 OFFSET $3",
                )
                .bind(feed.as_str())
                .bind(limit as i64)
                .bind(offset as i64)
                .fetch_all(self.pool.pool())
                .await
            }
            None => {
                sqlx::query(
                    "SELECT * FROM articles ORDER BY fetched_at DESC LIMIT $1 OFFSET $2",
                )
                .bind(limit as i64)
                .bind(offset as i64)
                .fetch_all(self.pool.pool())
                .await
            }
        }
        .map_err(|e| crate::CoreError::Storage(format!("Failed to find articles: {e}")))?;

        rows.iter().map(row_to_article).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM articles WHERE id = $1")
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to delete article: {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    async fn search(&self, query: &str, limit: usize) -> CoreResult<Vec<Article>> {
        let pattern = format!("%{query}%");
        let rows = sqlx::query(
            "SELECT * FROM articles WHERE title ILIKE $1 OR text ILIKE $2 ORDER BY fetched_at DESC LIMIT $3",
        )
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to search articles: {e}")))?;

        rows.iter().map(row_to_article).collect()
    }

    async fn count(&self) -> CoreResult<usize> {
        let row = sqlx::query("SELECT COUNT(*) AS count FROM articles")
            .fetch_one(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to count articles: {e}")))?;

        let count: i64 = row.get("count");
        Ok(count as usize)
    }
}

/// Convert a PostgreSQL row to an Article.
fn row_to_article(row: &sqlx::postgres::PgRow) -> CoreResult<Article> {
    let url_str: String = row.get("url");
    let source_feed_str: Option<String> = row.get("source_feed");
    let provenance_score: i16 = row.get("provenance_score");

    Ok(Article {
        id: row.get("id"),
        user_id: row.get("user_id"),
        url: Url::parse(&url_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid article URL: {e}")))?,
        title: row.get("title"),
        text: row.get("text"),
        raw_text: row.get("raw_text"),
        author: row.get("author"),
        published_at: row.get::<Option<DateTime<Utc>>, _>("published_at"),
        fetched_at: row.get("fetched_at"),
        emotional_score: row.get("emotional_score"),
        provenance_score: provenance_score as u8,
        source_feed: source_feed_str
            .map(|s| Url::parse(&s))
            .transpose()
            .map_err(|e| crate::CoreError::Storage(format!("Invalid source_feed URL: {e}")))?,
        created_at: row.get("created_at"),
    })
}
