//! SQLite implementation of the ArticleRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use url::Url;
use uuid::Uuid;

use crate::storage::traits::ArticleRepository;
use crate::storage::types::Article;
use crate::CoreResult;

use super::connection::SqlitePool;

/// SQLite-backed article repository.
pub struct SqliteArticleRepository {
    pool: SqlitePool,
}

impl SqliteArticleRepository {
    /// Create a new SQLite article repository.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ArticleRepository for SqliteArticleRepository {
    async fn save(&self, article: &Article) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO articles (
                id, url, title, text, raw_text, author,
                published_at, fetched_at, emotional_score,
                provenance_score, source_feed, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(article.id.to_string())
        .bind(article.url.as_str())
        .bind(&article.title)
        .bind(&article.text)
        .bind(&article.raw_text)
        .bind(&article.author)
        .bind(article.published_at.map(|dt| dt.to_rfc3339()))
        .bind(article.fetched_at.to_rfc3339())
        .bind(article.emotional_score)
        .bind(article.provenance_score as i32)
        .bind(article.source_feed.as_ref().map(|u| u.as_str()))
        .bind(article.created_at.to_rfc3339())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save article: {e}")))?;
        Ok(())
    }

    async fn update(&self, article: &Article) -> CoreResult<()> {
        sqlx::query(
            r#"
            UPDATE articles SET
                url = ?, title = ?, text = ?, raw_text = ?,
                author = ?, published_at = ?, fetched_at = ?,
                emotional_score = ?, provenance_score = ?, source_feed = ?,
                created_at = ?
            WHERE id = ?
            "#,
        )
        .bind(article.url.as_str())
        .bind(&article.title)
        .bind(&article.text)
        .bind(&article.raw_text)
        .bind(&article.author)
        .bind(article.published_at.map(|dt| dt.to_rfc3339()))
        .bind(article.fetched_at.to_rfc3339())
        .bind(article.emotional_score)
        .bind(article.provenance_score as i32)
        .bind(article.source_feed.as_ref().map(|u| u.as_str()))
        .bind(article.created_at.to_rfc3339())
        .bind(article.id.to_string())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update article: {e}")))?;
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Article>> {
        let row = sqlx::query("SELECT * FROM articles WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find article: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_article(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_url(&self, url: &Url) -> CoreResult<Option<Article>> {
        let row = sqlx::query("SELECT * FROM articles WHERE url = ?")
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
                    "SELECT * FROM articles WHERE source_feed = ? ORDER BY fetched_at DESC LIMIT ? OFFSET ?",
                )
                .bind(feed.as_str())
                .bind(limit as i64)
                .bind(offset as i64)
                .fetch_all(self.pool.pool())
                .await
            }
            None => {
                sqlx::query(
                    "SELECT * FROM articles ORDER BY fetched_at DESC LIMIT ? OFFSET ?",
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
        let result = sqlx::query("DELETE FROM articles WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to delete article: {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    async fn search(&self, query: &str, limit: usize) -> CoreResult<Vec<Article>> {
        let pattern = format!("%{query}%");
        let rows = sqlx::query(
            "SELECT * FROM articles WHERE title LIKE ? OR text LIKE ? ORDER BY fetched_at DESC LIMIT ?",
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
        let row = sqlx::query("SELECT COUNT(*) as count FROM articles")
            .fetch_one(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to count articles: {e}")))?;

        let count: i64 = row.get("count");
        Ok(count as usize)
    }
}

/// Convert a database row to an Article.
fn row_to_article(row: &sqlx::sqlite::SqliteRow) -> CoreResult<Article> {
    let id_str: String = row.get("id");
    let url_str: String = row.get("url");
    let published_at_str: Option<String> = row.get("published_at");
    let fetched_at_str: String = row.get("fetched_at");
    let source_feed_str: Option<String> = row.get("source_feed");
    let created_at_str: String = row.get("created_at");
    let provenance_score: i32 = row.get("provenance_score");

    Ok(Article {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid UUID: {e}")))?,
        user_id: None,
        url: Url::parse(&url_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid URL: {e}")))?,
        title: row.get("title"),
        text: row.get("text"),
        raw_text: row.get("raw_text"),
        author: row.get("author"),
        published_at: published_at_str
            .map(|s| DateTime::parse_from_rfc3339(&s))
            .transpose()
            .map_err(|e| crate::CoreError::Storage(format!("Invalid published_at date: {e}")))?
            .map(|dt| dt.with_timezone(&Utc)),
        fetched_at: DateTime::parse_from_rfc3339(&fetched_at_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid fetched_at date: {e}")))?
            .with_timezone(&Utc),
        emotional_score: row.get("emotional_score"),
        provenance_score: provenance_score as u8,
        source_feed: source_feed_str
            .map(|s| Url::parse(&s))
            .transpose()
            .map_err(|e| crate::CoreError::Storage(format!("Invalid source_feed URL: {e}")))?,
        created_at: DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid created_at date: {e}")))?
            .with_timezone(&Utc),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup() -> (SqlitePool, SqliteArticleRepository) {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create pool");
        let repo = SqliteArticleRepository::new(pool.clone());
        (pool, repo)
    }

    #[tokio::test]
    async fn test_save_and_find_article() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://example.com/article").unwrap();
        let mut article = Article::new(url.clone(), "Test Article", "Article content here.");
        article.author = Some("John Doe".to_string());
        article.emotional_score = 0.3;
        article.provenance_score = 75;

        repo.save(&article).await.expect("Failed to save article");

        let found = repo
            .find_by_id(article.id)
            .await
            .expect("Failed to find article")
            .expect("Article not found");

        assert_eq!(found.id, article.id);
        assert_eq!(found.url, url);
        assert_eq!(found.title, "Test Article");
        assert_eq!(found.author, Some("John Doe".to_string()));
        assert_eq!(found.provenance_score, 75);
    }

    #[tokio::test]
    async fn test_find_by_url() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://example.com/unique-article").unwrap();
        let article = Article::new(url.clone(), "Unique Article", "Content");

        repo.save(&article).await.expect("Failed to save article");

        let found = repo
            .find_by_url(&url)
            .await
            .expect("Failed to find article")
            .expect("Article not found");

        assert_eq!(found.id, article.id);
    }

    #[tokio::test]
    async fn test_update_article() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://example.com/update-test").unwrap();
        let mut article = Article::new(url, "Original Title", "Original content");

        repo.save(&article).await.expect("Failed to save article");

        article.title = "Updated Title".to_string();
        article.provenance_score = 90;

        repo.update(&article)
            .await
            .expect("Failed to update article");

        let found = repo
            .find_by_id(article.id)
            .await
            .expect("Failed to find article")
            .expect("Article not found");

        assert_eq!(found.title, "Updated Title");
        assert_eq!(found.provenance_score, 90);
    }

    #[tokio::test]
    async fn test_delete_article() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://example.com/delete-test").unwrap();
        let article = Article::new(url, "To Delete", "Content");

        repo.save(&article).await.expect("Failed to save article");

        let deleted = repo.delete(article.id).await.expect("Failed to delete");
        assert!(deleted);

        let found = repo.find_by_id(article.id).await.expect("Failed to query");
        assert!(found.is_none());
    }

    #[tokio::test]
    async fn test_count_articles() {
        let (_pool, repo) = setup().await;

        assert_eq!(repo.count().await.unwrap(), 0);

        for i in 0..3 {
            let url = Url::parse(&format!("https://example.com/article-{i}")).unwrap();
            let article = Article::new(url, format!("Article {i}"), "Content");
            repo.save(&article).await.unwrap();
        }

        assert_eq!(repo.count().await.unwrap(), 3);
    }

    #[tokio::test]
    async fn test_search_articles() {
        let (_pool, repo) = setup().await;

        let url1 = Url::parse("https://example.com/search-1").unwrap();
        let article1 = Article::new(url1, "Climate Change Report", "Global warming effects");
        repo.save(&article1).await.unwrap();

        let url2 = Url::parse("https://example.com/search-2").unwrap();
        let article2 = Article::new(url2, "Economic News", "Stock market updates");
        repo.save(&article2).await.unwrap();

        let results = repo.search("Climate", 10).await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Climate Change Report");
    }
}
