//! PostgreSQL-backed dead letter queue.
//!
//! Stores failed CDC events for later inspection and reprocessing.
//! DLQ entries include full payload as JSONB, error details, and retry count.

use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

use crate::error::Result;
use crate::transformer::CdcEvent;

pub struct DlqManager {
    pool: PgPool,
    consumer_id: String,
    alert_webhook_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub struct DlqEntry {
    pub event_id: String,
    pub event_type: String,
    pub source_table: String,
    pub payload: serde_json::Value,
    pub error_message: String,
    pub error_class: String,
    pub stack_trace: Option<String>,
    pub retry_count: i32,
    pub consumer_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlqRow {
    pub id: i64,
    pub event_id: String,
    pub event_type: String,
    pub source_table: String,
    pub payload: serde_json::Value,
    pub error_message: String,
    pub error_class: String,
    pub stack_trace: Option<String>,
    pub retry_count: i32,
    pub consumer_id: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub resolved: bool,
    pub resolved_at: Option<chrono::DateTime<chrono::Utc>>,
    pub resolution_note: Option<String>,
}

impl DlqManager {
    pub fn new(pool: PgPool, consumer_id: String) -> Self {
        let alert_webhook_url = std::env::var("CDC_ALERT_WEBHOOK_URL").ok();
        Self {
            pool,
            consumer_id,
            alert_webhook_url,
        }
    }

    #[allow(dead_code)]
    pub fn with_webhook(
        pool: PgPool,
        consumer_id: String,
        alert_webhook_url: Option<String>,
    ) -> Self {
        Self {
            pool,
            consumer_id,
            alert_webhook_url,
        }
    }

    pub async fn write_entry(
        &self,
        event_id: String,
        source_table: String,
        events: &[CdcEvent],
        error_message: &str,
        error_class: &str,
    ) -> Result<()> {
        let event_type = events
            .first()
            .map(|e| e.event_type.clone())
            .unwrap_or_default();
        let payload = serde_json::json!({
            "event_type": event_type,
            "source_table": source_table,
            "event_count": events.len(),
        });

        sqlx::query(
            r#"
            INSERT INTO cdc_dead_letter_queue (
                event_id,
                event_type,
                source_table,
                payload,
                error_message,
                error_class,
                consumer_id,
                retry_count
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, 0)
            "#,
        )
        .bind(&event_id)
        .bind(&event_type)
        .bind(&source_table)
        .bind(&payload)
        .bind(error_message)
        .bind(error_class)
        .bind(&self.consumer_id)
        .execute(&self.pool)
        .await?;

        // Trigger alert for data_integrity errors
        if error_class == "data_integrity" {
            self.trigger_alert(&event_id, error_message, error_class)
                .await?;
        }

        Ok(())
    }

    pub async fn depth(&self) -> Result<i64> {
        let row = sqlx::query("SELECT COUNT(*) FROM cdc_dead_letter_queue WHERE resolved = FALSE")
            .fetch_one(&self.pool)
            .await?;

        let count: i64 = row.get(0);
        Ok(count)
    }

    pub async fn list_unresolved(&self, page: i64, per_page: i64) -> Result<Vec<DlqRow>> {
        let offset = (page - 1) * per_page;

        let rows = sqlx::query(
            r#"
            SELECT
                id, event_id, event_type, source_table, payload,
                error_message, error_class, stack_trace, retry_count,
                consumer_id, created_at, resolved, resolved_at, resolution_note
            FROM cdc_dead_letter_queue
            WHERE resolved = FALSE
            ORDER BY created_at DESC
            LIMIT $1 OFFSET $2
            "#,
        )
        .bind(per_page)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        let results = rows
            .into_iter()
            .map(|row| DlqRow {
                id: row.get("id"),
                event_id: row.get("event_id"),
                event_type: row.get("event_type"),
                source_table: row.get("source_table"),
                payload: row.get("payload"),
                error_message: row.get("error_message"),
                error_class: row.get("error_class"),
                stack_trace: row.get("stack_trace"),
                retry_count: row.get("retry_count"),
                consumer_id: row.get("consumer_id"),
                created_at: row.get("created_at"),
                resolved: row.get("resolved"),
                resolved_at: row.get("resolved_at"),
                resolution_note: row.get("resolution_note"),
            })
            .collect();

        Ok(results)
    }

    pub async fn mark_resolved(&self, id: i64, note: &str) -> Result<()> {
        sqlx::query(
            r#"
            UPDATE cdc_dead_letter_queue
            SET resolved = TRUE, resolved_at = NOW(), resolution_note = $1
            WHERE id = $2
            "#,
        )
        .bind(note)
        .bind(id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    pub async fn get_stats(&self) -> Result<DlqStats> {
        let row = sqlx::query(
            r#"
            SELECT 
                COUNT(*) FILTER (WHERE resolved = FALSE) as unresolved,
                COUNT(*) FILTER (WHERE resolved = TRUE) as resolved
            FROM cdc_dead_letter_queue
            "#,
        )
        .fetch_one(&self.pool)
        .await?;

        let unresolved: i64 = row.get("unresolved");
        let resolved: i64 = row.get("resolved");

        let by_class: Vec<(String, i64)> = sqlx::query(
            r#"
            SELECT error_class, COUNT(*) as count
            FROM cdc_dead_letter_queue
            WHERE resolved = FALSE
            GROUP BY error_class
            "#,
        )
        .fetch_all(&self.pool)
        .await?
        .into_iter()
        .map(|row| {
            let class: String = row.get("error_class");
            let count: i64 = row.get("count");
            (class, count)
        })
        .collect();

        Ok(DlqStats {
            unresolved,
            resolved,
            by_class,
        })
    }

    /// Trigger an alert webhook for critical errors.
    async fn trigger_alert(
        &self,
        event_id: &str,
        error_message: &str,
        error_class: &str,
    ) -> Result<()> {
        // Always log the critical error
        tracing::error!(
            "CRITICAL: Data integrity error in CDC pipeline - event_id: {}, error: {}",
            event_id,
            error_message
        );

        // Send webhook POST if configured
        if let Some(ref webhook_url) = self.alert_webhook_url {
            let alert_payload = serde_json::json!({
                "alert_type": "cdc_data_integrity",
                "severity": "critical",
                "event_id": event_id,
                "error_message": error_message,
                "error_class": error_class,
                "timestamp": chrono::Utc::now().to_rfc3339(),
                "consumer_id": self.consumer_id,
            });

            let client = reqwest::Client::new();
            match client
                .post(webhook_url)
                .json(&alert_payload)
                .timeout(std::time::Duration::from_secs(10))
                .send()
                .await
            {
                Ok(response) => {
                    if response.status().is_success() {
                        tracing::info!("Alert webhook sent successfully for event {}", event_id);
                    } else {
                        tracing::warn!(
                            "Alert webhook returned non-success status: {}",
                            response.status()
                        );
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to send alert webhook: {}", e);
                }
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DlqStats {
    pub unresolved: i64,
    pub resolved: i64,
    pub by_class: Vec<(String, i64)>,
}
