//! SQLite implementation of the EvidenceChainRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::EvidenceChainRepository;
use crate::storage::types::StoredEvidenceChain;
use crate::CoreResult;

use super::connection::SqlitePool;

/// SQLite-backed evidence chain repository.
pub struct SqliteEvidenceChainRepository {
    pool: SqlitePool,
}

impl SqliteEvidenceChainRepository {
    /// Create a new SQLite evidence chain repository.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl EvidenceChainRepository for SqliteEvidenceChainRepository {
    async fn save(&self, chain: &StoredEvidenceChain) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO evidence_chain (
                id, claim_id, chain_data, credibility_score,
                has_primary_source, max_depth, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(chain.id.to_string())
        .bind(chain.claim_id.to_string())
        .bind(&chain.chain_data)
        .bind(chain.credibility_score as i32)
        .bind(chain.has_primary_source)
        .bind(chain.max_depth as i32)
        .bind(chain.created_at.to_rfc3339())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save evidence chain: {e}")))?;
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<StoredEvidenceChain>> {
        let row = sqlx::query("SELECT * FROM evidence_chain WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to find evidence chain: {e}"))
            })?;

        match row {
            Some(row) => Ok(Some(row_to_evidence_chain(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_claim(&self, claim_id: Uuid) -> CoreResult<Vec<StoredEvidenceChain>> {
        let rows =
            sqlx::query("SELECT * FROM evidence_chain WHERE claim_id = ? ORDER BY created_at DESC")
                .bind(claim_id.to_string())
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!(
                        "Failed to find evidence chains by claim: {e}"
                    ))
                })?;

        rows.iter().map(row_to_evidence_chain).collect()
    }

    async fn find_verified(
        &self,
        limit: usize,
        offset: usize,
    ) -> CoreResult<Vec<StoredEvidenceChain>> {
        let rows = sqlx::query(
            r#"
            SELECT * FROM evidence_chain 
            WHERE has_primary_source = 1 
            ORDER BY credibility_score DESC, created_at DESC 
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to find verified evidence chains: {e}"))
        })?;

        rows.iter().map(row_to_evidence_chain).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM evidence_chain WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to delete evidence chain: {e}"))
            })?;

        Ok(result.rows_affected() > 0)
    }
}

/// Convert a database row to a StoredEvidenceChain.
fn row_to_evidence_chain(row: &sqlx::sqlite::SqliteRow) -> CoreResult<StoredEvidenceChain> {
    let id_str: String = row.get("id");
    let claim_id_str: String = row.get("claim_id");
    let created_at_str: String = row.get("created_at");
    let credibility_score: i32 = row.get("credibility_score");
    let max_depth: i32 = row.get("max_depth");

    Ok(StoredEvidenceChain {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid evidence chain UUID: {e}")))?,
        claim_id: Uuid::parse_str(&claim_id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid claim_id UUID: {e}")))?,
        chain_data: row.get("chain_data"),
        credibility_score: credibility_score as u8,
        has_primary_source: row.get("has_primary_source"),
        max_depth: max_depth as u8,
        created_at: DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid created_at: {e}")))?
            .with_timezone(&Utc),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::sqlite::{SqliteArticleRepository, SqliteClaimRepository};
    use crate::storage::types::{Article, Claim};
    use crate::storage::{ArticleRepository, ClaimRepository};

    async fn setup() -> (
        SqlitePool,
        SqliteArticleRepository,
        SqliteClaimRepository,
        SqliteEvidenceChainRepository,
    ) {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create pool");
        let article_repo = SqliteArticleRepository::new(pool.clone());
        let claim_repo = SqliteClaimRepository::new(pool.clone());
        let chain_repo = SqliteEvidenceChainRepository::new(pool.clone());
        (pool, article_repo, claim_repo, chain_repo)
    }

    async fn create_test_claim(
        article_repo: &SqliteArticleRepository,
        claim_repo: &SqliteClaimRepository,
    ) -> Claim {
        let url = Url::parse(&format!("https://example.com/article-{}", Uuid::new_v4())).unwrap();
        let article = Article::new(url, "Test Article", "Content");
        article_repo.save(&article).await.unwrap();

        let claim = Claim::new("Subject", "predicate", "object", article.id);
        claim_repo.save(&claim).await.unwrap();
        claim
    }

    use url::Url;

    #[tokio::test]
    async fn test_save_and_find_evidence_chain() {
        let (_pool, article_repo, claim_repo, chain_repo) = setup().await;
        let claim = create_test_claim(&article_repo, &claim_repo).await;

        let chain = StoredEvidenceChain {
            id: Uuid::new_v4(),
            claim_id: claim.id,
            chain_data: r#"{"sources": ["https://example.gov/doc.pdf"]}"#.to_string(),
            credibility_score: 85,
            has_primary_source: true,
            max_depth: 3,
            created_at: Utc::now(),
        };

        chain_repo
            .save(&chain)
            .await
            .expect("Failed to save evidence chain");

        let found = chain_repo
            .find_by_id(chain.id)
            .await
            .expect("Failed to find evidence chain")
            .expect("Evidence chain not found");

        assert_eq!(found.id, chain.id);
        assert_eq!(found.claim_id, claim.id);
        assert_eq!(found.credibility_score, 85);
        assert!(found.has_primary_source);
        assert_eq!(found.max_depth, 3);
    }

    #[tokio::test]
    async fn test_find_by_claim() {
        let (_pool, article_repo, claim_repo, chain_repo) = setup().await;
        let claim = create_test_claim(&article_repo, &claim_repo).await;

        // Create multiple evidence chains for the same claim
        for i in 0..3 {
            let chain = StoredEvidenceChain {
                id: Uuid::new_v4(),
                claim_id: claim.id,
                chain_data: format!(r#"{{"depth": {i}}}"#),
                credibility_score: 50 + (i * 10) as u8,
                has_primary_source: i % 2 == 0,
                max_depth: i as u8,
                created_at: Utc::now(),
            };
            chain_repo.save(&chain).await.unwrap();
        }

        let chains = chain_repo.find_by_claim(claim.id).await.unwrap();
        assert_eq!(chains.len(), 3);
    }

    #[tokio::test]
    async fn test_find_verified() {
        let (_pool, article_repo, claim_repo, chain_repo) = setup().await;
        let claim = create_test_claim(&article_repo, &claim_repo).await;

        // Create verified chain
        let verified = StoredEvidenceChain {
            id: Uuid::new_v4(),
            claim_id: claim.id,
            chain_data: r#"{"verified": true}"#.to_string(),
            credibility_score: 90,
            has_primary_source: true,
            max_depth: 2,
            created_at: Utc::now(),
        };
        chain_repo.save(&verified).await.unwrap();

        // Create unverified chain
        let unverified = StoredEvidenceChain {
            id: Uuid::new_v4(),
            claim_id: claim.id,
            chain_data: r#"{"verified": false}"#.to_string(),
            credibility_score: 30,
            has_primary_source: false,
            max_depth: 1,
            created_at: Utc::now(),
        };
        chain_repo.save(&unverified).await.unwrap();

        let verified_chains = chain_repo.find_verified(10, 0).await.unwrap();
        assert_eq!(verified_chains.len(), 1);
        assert!(verified_chains[0].has_primary_source);
    }

    #[tokio::test]
    async fn test_delete_evidence_chain() {
        let (_pool, article_repo, claim_repo, chain_repo) = setup().await;
        let claim = create_test_claim(&article_repo, &claim_repo).await;

        let chain = StoredEvidenceChain {
            id: Uuid::new_v4(),
            claim_id: claim.id,
            chain_data: r#"{}"#.to_string(),
            credibility_score: 50,
            has_primary_source: false,
            max_depth: 1,
            created_at: Utc::now(),
        };
        chain_repo.save(&chain).await.unwrap();

        let deleted = chain_repo.delete(chain.id).await.unwrap();
        assert!(deleted);

        let found = chain_repo.find_by_id(chain.id).await.unwrap();
        assert!(found.is_none());
    }
}
