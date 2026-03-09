//! PostgreSQL implementation of the EvidenceChainRepository trait.

use async_trait::async_trait;
use sqlx::Row;
use uuid::Uuid;

use crate::storage::traits::EvidenceChainRepository;
use crate::storage::types::StoredEvidenceChain;
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed evidence chain repository.
pub struct PgEvidenceChainRepository {
    pool: PgPool,
}

impl PgEvidenceChainRepository {
    /// Create a new PostgreSQL evidence chain repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl EvidenceChainRepository for PgEvidenceChainRepository {
    async fn save(&self, chain: &StoredEvidenceChain) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO evidence_chain (
                id, claim_id, chain_data, credibility_score,
                has_primary_source, max_depth, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(chain.id)
        .bind(chain.claim_id)
        .bind(&chain.chain_data)
        .bind(chain.credibility_score as i16)
        .bind(chain.has_primary_source)
        .bind(chain.max_depth as i16)
        .bind(chain.created_at)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save evidence chain: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<StoredEvidenceChain>> {
        let row = sqlx::query("SELECT * FROM evidence_chain WHERE id = $1")
            .bind(id)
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
        let rows = sqlx::query(
            "SELECT * FROM evidence_chain WHERE claim_id = $1 ORDER BY created_at DESC",
        )
        .bind(claim_id)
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
            WHERE has_primary_source = TRUE
            ORDER BY credibility_score DESC, created_at DESC
            LIMIT $1 OFFSET $2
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
        let result = sqlx::query("DELETE FROM evidence_chain WHERE id = $1")
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to delete evidence chain: {e}"))
            })?;

        Ok(result.rows_affected() > 0)
    }
}

/// Convert a PostgreSQL row to a StoredEvidenceChain.
fn row_to_evidence_chain(row: &sqlx::postgres::PgRow) -> CoreResult<StoredEvidenceChain> {
    let credibility_score: i16 = row.get("credibility_score");
    let max_depth: i16 = row.get("max_depth");

    Ok(StoredEvidenceChain {
        id: row.get("id"),
        claim_id: row.get("claim_id"),
        chain_data: row.get("chain_data"),
        credibility_score: credibility_score as u8,
        has_primary_source: row.get("has_primary_source"),
        max_depth: max_depth as u8,
        created_at: row.get("created_at"),
    })
}
