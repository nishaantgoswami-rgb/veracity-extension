//! PostgreSQL implementation of the ClaimRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use url::Url;
use uuid::Uuid;

use crate::analysis::FactConfidence;
use crate::storage::traits::ClaimRepository;
use crate::storage::types::Claim;
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed claim repository.
pub struct PgClaimRepository {
    pool: PgPool,
}

impl PgClaimRepository {
    /// Create a new PostgreSQL claim repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ClaimRepository for PgClaimRepository {
    async fn save(&self, claim: &Claim) -> CoreResult<()> {
        sqlx::query(
            r#"
            INSERT INTO claims (
                id, subject, predicate, object, claim_date,
                primary_source_url, is_hearsay, confidence_score,
                article_id, community_note_id, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(claim.id)
        .bind(&claim.subject)
        .bind(&claim.predicate)
        .bind(&claim.object)
        .bind(claim.claim_date)
        .bind(claim.primary_source_url.as_ref().map(|u| u.as_str()))
        .bind(claim.is_hearsay)
        .bind(claim.confidence.score() as i16)
        .bind(claim.article_id)
        .bind(&claim.community_note_id)
        .bind(claim.created_at)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save claim: {e}")))?;

        Ok(())
    }

    async fn update(&self, claim: &Claim) -> CoreResult<()> {
        sqlx::query(
            r#"
            UPDATE claims SET
                subject = $1, predicate = $2, object = $3, claim_date = $4,
                primary_source_url = $5, is_hearsay = $6, confidence_score = $7,
                article_id = $8, community_note_id = $9
            WHERE id = $10
            "#,
        )
        .bind(&claim.subject)
        .bind(&claim.predicate)
        .bind(&claim.object)
        .bind(claim.claim_date)
        .bind(claim.primary_source_url.as_ref().map(|u| u.as_str()))
        .bind(claim.is_hearsay)
        .bind(claim.confidence.score() as i16)
        .bind(claim.article_id)
        .bind(&claim.community_note_id)
        .bind(claim.id)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update claim: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Claim>> {
        let row = sqlx::query("SELECT * FROM claims WHERE id = $1")
            .bind(id)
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
            sqlx::query("SELECT * FROM claims WHERE article_id = $1 ORDER BY created_at DESC")
                .bind(article_id)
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
            "SELECT * FROM claims WHERE subject ILIKE $1 ORDER BY created_at DESC LIMIT $2",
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
            "SELECT * FROM claims WHERE is_hearsay = TRUE ORDER BY created_at DESC LIMIT $1 OFFSET $2",
        )
        .bind(limit as i64)
        .bind(offset as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to find hearsay claims: {e}"))
        })?;

        rows.iter().map(row_to_claim).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM claims WHERE id = $1")
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to delete claim: {e}")))?;

        Ok(result.rows_affected() > 0)
    }

    async fn delete_by_article(&self, article_id: Uuid) -> CoreResult<usize> {
        let result = sqlx::query("DELETE FROM claims WHERE article_id = $1")
            .bind(article_id)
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
            WHERE subject ILIKE $1 OR predicate ILIKE $2 OR object ILIKE $3
            ORDER BY created_at DESC LIMIT $4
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

/// Convert a PostgreSQL row to a Claim.
fn row_to_claim(row: &sqlx::postgres::PgRow) -> CoreResult<Claim> {
    let primary_source_url_str: Option<String> = row.get("primary_source_url");
    let confidence_score: i16 = row.get("confidence_score");

    Ok(Claim {
        id: row.get("id"),
        subject: row.get("subject"),
        predicate: row.get("predicate"),
        object: row.get("object"),
        claim_date: row.get::<Option<DateTime<Utc>>, _>("claim_date"),
        primary_source_url: primary_source_url_str
            .map(|s| Url::parse(&s))
            .transpose()
            .map_err(|e| crate::CoreError::Storage(format!("Invalid primary_source_url: {e}")))?,
        is_hearsay: row.get("is_hearsay"),
        confidence: score_to_confidence(confidence_score as i32),
        article_id: row.get("article_id"),
        community_note_id: row.get("community_note_id"),
        created_at: row.get("created_at"),
    })
}

/// Convert a numeric confidence score to a FactConfidence enum.
fn score_to_confidence(score: i32) -> FactConfidence {
    match score {
        90..=100 => FactConfidence::VeryHigh,
        70..=89 => FactConfidence::High,
        40..=69 => FactConfidence::Medium,
        _ => FactConfidence::Low,
    }
}
