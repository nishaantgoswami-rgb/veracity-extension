//! SQLite implementation of the ClaimRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use url::Url;
use uuid::Uuid;

use crate::analysis::FactConfidence;
use crate::storage::traits::ClaimRepository;
use crate::storage::types::Claim;
use crate::CoreResult;

use super::connection::SqlitePool;

/// SQLite-backed claim repository.
pub struct SqliteClaimRepository {
    pool: SqlitePool,
}

impl SqliteClaimRepository {
    /// Create a new SQLite claim repository.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ClaimRepository for SqliteClaimRepository {
    async fn save(&self, claim: &Claim) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO claims (
                id, subject, predicate, object, claim_date,
                primary_source_url, is_hearsay, confidence_score,
                article_id, community_note_id, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(claim.id.to_string())
        .bind(&claim.subject)
        .bind(&claim.predicate)
        .bind(&claim.object)
        .bind(claim.claim_date.map(|dt| dt.to_rfc3339()))
        .bind(claim.primary_source_url.as_ref().map(|u| u.as_str()))
        .bind(claim.is_hearsay)
        .bind(claim.confidence.score() as i32)
        .bind(claim.article_id.to_string())
        .bind(&claim.community_note_id)
        .bind(claim.created_at.to_rfc3339())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save claim: {e}")))?;
        Ok(())
    }

    async fn update(&self, claim: &Claim) -> CoreResult<()> {
        sqlx::query(
            r#"
            UPDATE claims SET
                subject = ?, predicate = ?, object = ?, claim_date = ?,
                primary_source_url = ?, is_hearsay = ?, confidence_score = ?,
                article_id = ?, community_note_id = ?
            WHERE id = ?
            "#,
        )
        .bind(&claim.subject)
        .bind(&claim.predicate)
        .bind(&claim.object)
        .bind(claim.claim_date.map(|dt| dt.to_rfc3339()))
        .bind(claim.primary_source_url.as_ref().map(|u| u.as_str()))
        .bind(claim.is_hearsay)
        .bind(claim.confidence.score() as i32)
        .bind(claim.article_id.to_string())
        .bind(&claim.community_note_id)
        .bind(claim.id.to_string())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update claim: {e}")))?;
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Claim>> {
        let row = sqlx::query("SELECT * FROM claims WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find claim: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_claim(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_article(&self, article_id: Uuid) -> CoreResult<Vec<Claim>> {
        let rows =
            sqlx::query("SELECT * FROM claims WHERE article_id = ? ORDER BY created_at DESC")
                .bind(article_id.to_string())
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!("Failed to find claims by article: {e}"))
                })?;

        rows.iter().map(row_to_claim).collect()
    }

    async fn find_by_subject(&self, subject: &str, limit: usize) -> CoreResult<Vec<Claim>> {
        let pattern = format!("%{subject}%");
        let rows = sqlx::query(
            "SELECT * FROM claims WHERE subject LIKE ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(&pattern)
        .bind(limit as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to find claims by subject: {e}")))?;

        rows.iter().map(row_to_claim).collect()
    }

    async fn find_hearsay(&self, limit: usize, offset: usize) -> CoreResult<Vec<Claim>> {
        let rows = sqlx::query(
            "SELECT * FROM claims WHERE is_hearsay = 1 ORDER BY created_at DESC LIMIT ? OFFSET ?",
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to find hearsay claims: {e}")))?;

        rows.iter().map(row_to_claim).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM claims WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to delete claim: {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_by_article(&self, article_id: Uuid) -> CoreResult<usize> {
        let result = sqlx::query("DELETE FROM claims WHERE article_id = ?")
            .bind(article_id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to delete claims by article: {e}"))
            })?;

        Ok(result.rows_affected() as usize)
    }

    async fn search(&self, query: &str, limit: usize) -> CoreResult<Vec<Claim>> {
        let pattern = format!("%{query}%");
        let rows = sqlx::query(
            r#"
            SELECT * FROM claims 
            WHERE subject LIKE ? OR predicate LIKE ? OR object LIKE ?
            ORDER BY created_at DESC LIMIT ?
            "#,
        )
        .bind(&pattern)
        .bind(&pattern)
        .bind(&pattern)
        .bind(limit as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to search claims: {e}")))?;

        rows.iter().map(row_to_claim).collect()
    }
}

/// Convert a database row to a Claim.
fn row_to_claim(row: &sqlx::sqlite::SqliteRow) -> CoreResult<Claim> {
    let id_str: String = row.get("id");
    let article_id_str: String = row.get("article_id");
    let claim_date_str: Option<String> = row.get("claim_date");
    let primary_source_url_str: Option<String> = row.get("primary_source_url");
    let created_at_str: String = row.get("created_at");
    let confidence_score: i32 = row.get("confidence_score");

    Ok(Claim {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid claim UUID: {e}")))?,
        subject: row.get("subject"),
        predicate: row.get("predicate"),
        object: row.get("object"),
        claim_date: claim_date_str
            .map(|s| DateTime::parse_from_rfc3339(&s))
            .transpose()
            .map_err(|e| crate::CoreError::Storage(format!("Invalid claim_date: {e}")))?
            .map(|dt| dt.with_timezone(&Utc)),
        primary_source_url: primary_source_url_str
            .map(|s| Url::parse(&s))
            .transpose()
            .map_err(|e| crate::CoreError::Storage(format!("Invalid primary_source_url: {e}")))?,
        is_hearsay: row.get("is_hearsay"),
        confidence: score_to_confidence(confidence_score),
        article_id: Uuid::parse_str(&article_id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid article_id UUID: {e}")))?,
        community_note_id: row.get("community_note_id"),
        created_at: DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid created_at: {e}")))?
            .with_timezone(&Utc),
    })
}

/// Convert a confidence score to FactConfidence enum.
fn score_to_confidence(score: i32) -> FactConfidence {
    match score {
        90..=100 => FactConfidence::VeryHigh,
        70..=89 => FactConfidence::High,
        40..=69 => FactConfidence::Medium,
        _ => FactConfidence::Low,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::sqlite::SqliteArticleRepository;
    use crate::storage::types::Article;
    use crate::storage::ArticleRepository;

    async fn setup() -> (SqlitePool, SqliteArticleRepository, SqliteClaimRepository) {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create pool");
        let article_repo = SqliteArticleRepository::new(pool.clone());
        let claim_repo = SqliteClaimRepository::new(pool.clone());
        (pool, article_repo, claim_repo)
    }

    async fn create_test_article(repo: &SqliteArticleRepository) -> Article {
        let url = Url::parse(&format!("https://example.com/article-{}", Uuid::new_v4())).unwrap();
        let article = Article::new(url, "Test Article", "Content");
        repo.save(&article).await.unwrap();
        article
    }

    #[tokio::test]
    async fn test_save_and_find_claim() {
        let (_pool, article_repo, claim_repo) = setup().await;
        let article = create_test_article(&article_repo).await;

        let mut claim = Claim::new("Senator Smith", "introduced", "Bill 2024-456", article.id);
        claim.is_hearsay = false;
        claim.confidence = FactConfidence::High;

        claim_repo.save(&claim).await.expect("Failed to save claim");

        let found = claim_repo
            .find_by_id(claim.id)
            .await
            .expect("Failed to find claim")
            .expect("Claim not found");

        assert_eq!(found.id, claim.id);
        assert_eq!(found.subject, "Senator Smith");
        assert_eq!(found.predicate, "introduced");
        assert_eq!(found.object, "Bill 2024-456");
        assert!(!found.is_hearsay);
    }

    #[tokio::test]
    async fn test_find_by_article() {
        let (_pool, article_repo, claim_repo) = setup().await;
        let article = create_test_article(&article_repo).await;

        for i in 0..3 {
            let claim = Claim::new(format!("Subject {i}"), "action", "object", article.id);
            claim_repo.save(&claim).await.unwrap();
        }

        let claims = claim_repo.find_by_article(article.id).await.unwrap();
        assert_eq!(claims.len(), 3);
    }

    #[tokio::test]
    async fn test_find_hearsay_claims() {
        let (_pool, article_repo, claim_repo) = setup().await;
        let article = create_test_article(&article_repo).await;

        // Create a non-hearsay claim
        let claim1 = Claim::new("Subject 1", "action", "object", article.id);
        claim_repo.save(&claim1).await.unwrap();

        // Create hearsay claims
        for i in 0..2 {
            let mut claim = Claim::new(format!("Anonymous {i}"), "said", "something", article.id);
            claim.is_hearsay = true;
            claim_repo.save(&claim).await.unwrap();
        }

        let hearsay = claim_repo.find_hearsay(10, 0).await.unwrap();
        assert_eq!(hearsay.len(), 2);
        assert!(hearsay.iter().all(|c| c.is_hearsay));
    }

    #[tokio::test]
    async fn test_delete_claims_by_article() {
        let (_pool, article_repo, claim_repo) = setup().await;
        let article = create_test_article(&article_repo).await;

        for i in 0..5 {
            let claim = Claim::new(format!("Subject {i}"), "action", "object", article.id);
            claim_repo.save(&claim).await.unwrap();
        }

        let deleted = claim_repo.delete_by_article(article.id).await.unwrap();
        assert_eq!(deleted, 5);

        let claims = claim_repo.find_by_article(article.id).await.unwrap();
        assert!(claims.is_empty());
    }

    #[tokio::test]
    async fn test_search_claims() {
        let (_pool, article_repo, claim_repo) = setup().await;
        let article = create_test_article(&article_repo).await;

        let claim1 = Claim::new("President Biden", "signed", "Executive Order", article.id);
        let claim2 = Claim::new("Senator Smith", "introduced", "Climate Bill", article.id);
        claim_repo.save(&claim1).await.unwrap();
        claim_repo.save(&claim2).await.unwrap();

        let results = claim_repo.search("Climate", 10).await.unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].object, "Climate Bill");
    }
}
