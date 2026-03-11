//! Staging publisher: polls cdc_staging_events and publishes to Redis Streams.

use std::time::Duration;

use chrono::{DateTime, Utc};
use redis::{aio::MultiplexedConnection, AsyncCommands, RedisResult};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

use crate::config::CdcConfig;
use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StagingEvent {
    pub id: i64,
    pub event_type: String,
    pub source_table: String,
    pub batch_id: String,
    pub user_id: String,
    pub workspace_id: Option<String>,
    pub row_count: Option<i32>,
    pub min_created_at: Option<DateTime<Utc>>,
    pub max_created_at: Option<DateTime<Utc>>,
}

pub struct StagingPublisher {
    pg_pool: PgPool,
    redis_client: redis::Client,
    config: CdcConfig,
}

impl StagingPublisher {
    pub fn new(pg_pool: PgPool, redis_client: redis::Client, config: CdcConfig) -> Self {
        Self {
            pg_pool,
            redis_client,
            config,
        }
    }

    pub async fn run(&self) -> Result<()> {
        loop {
            if self.acquire_advisory_lock().await? {
                tracing::info!("Acquired advisory lock, starting staging publisher");
                self.run_poll_loop().await?;
            } else {
                tracing::warn!(
                    "Could not acquire advisory lock, another publisher may be running. Standing by."
                );
                self.standby_loop().await?;
            }
        }
    }

    async fn run_poll_loop(&self) -> Result<()> {
        let mut interval =
            tokio::time::interval(Duration::from_millis(self.config.poll_interval_ms));

        loop {
            interval.tick().await;

            if let Err(e) = self.process_pending_events().await {
                tracing::error!("Error processing pending events: {}", e);
            }
        }
    }

    async fn standby_loop(&self) -> Result<()> {
        let mut interval = tokio::time::interval(Duration::from_secs(5));

        loop {
            interval.tick().await;

            if self.acquire_advisory_lock().await? {
                tracing::info!("Acquired advisory lock, becoming active publisher");
                return Ok(());
            }
        }
    }

    async fn acquire_advisory_lock(&self) -> Result<bool> {
        let result = sqlx::query("SELECT pg_try_advisory_lock(42)")
            .fetch_one(&self.pg_pool)
            .await?;

        let locked: bool = result.get(0);
        Ok(locked)
    }

    async fn process_pending_events(&self) -> Result<()> {
        let events = self.fetch_pending_events().await?;

        if events.is_empty() {
            return Ok(());
        }

        let mut redis_conn = self.redis_client.get_multiplexed_async_connection().await?;

        for event in events {
            if let Err(e) = self.process_event(&mut redis_conn, event).await {
                tracing::error!("Failed to process event: {}", e);
            }
        }

        Ok(())
    }

    async fn fetch_pending_events(&self) -> Result<Vec<StagingEvent>> {
        let rows = sqlx::query(
            r#"
            SELECT id, event_type, source_table, batch_id, user_id, workspace_id,
                   row_count, min_created_at, max_created_at
            FROM cdc_staging_events
            WHERE published = FALSE
            ORDER BY id
            LIMIT 100
            "#,
        )
        .fetch_all(&self.pg_pool)
        .await?;

        let events = rows
            .into_iter()
            .map(|row| {
                let id: i64 = row.get("id");
                let event_type: String = row.get("event_type");
                let source_table: String = row.get("source_table");
                let batch_id: String = row.get("batch_id");
                let user_id: String = row.get("user_id");
                let workspace_id: Option<String> = row.get("workspace_id");
                let row_count: Option<i32> = row.get("row_count");
                let min_created_at: Option<DateTime<Utc>> = row.get("min_created_at");
                let max_created_at: Option<DateTime<Utc>> = row.get("max_created_at");

                StagingEvent {
                    id,
                    event_type,
                    source_table,
                    batch_id,
                    user_id,
                    workspace_id,
                    row_count,
                    min_created_at,
                    max_created_at,
                }
            })
            .collect();

        Ok(events)
    }

    async fn process_event(
        &self,
        redis_conn: &mut MultiplexedConnection,
        event: StagingEvent,
    ) -> Result<()> {
        if event.user_id.is_empty() {
            tracing::warn!(
                "Event {} has empty user_id, writing to DLQ and skipping",
                event.id
            );
            self.write_dlq_entry(&event, "user_id is empty", "data_integrity")
                .await?;
            return Ok(());
        }

        let fields = self.build_event_fields(&event);

        let stream_key = &self.config.redis_stream_key;
        let result: RedisResult<String> = redis_conn.xadd(stream_key, "*", &fields).await;

        match result {
            Ok(message_id) => {
                tracing::debug!(
                    "Published event {} to {} with message_id {}",
                    event.id,
                    stream_key,
                    message_id
                );
                self.mark_published(event.id).await?;
            }
            Err(e) => {
                tracing::error!("XADD failed for event {}: {}", event.id, e);
            }
        }

        Ok(())
    }

    fn build_event_fields(&self, event: &StagingEvent) -> Vec<(&'static str, String)> {
        vec![
            ("event_type", event.event_type.clone()),
            ("source_table", event.source_table.clone()),
            ("batch_id", event.batch_id.clone()),
            ("user_id", event.user_id.clone()),
            (
                "workspace_id",
                event.workspace_id.as_deref().unwrap_or("").to_string(),
            ),
            (
                "row_count",
                event.row_count.map(|v| v.to_string()).unwrap_or_default(),
            ),
            (
                "min_created_at",
                event
                    .min_created_at
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_default(),
            ),
            (
                "max_created_at",
                event
                    .max_created_at
                    .map(|dt| dt.to_rfc3339())
                    .unwrap_or_default(),
            ),
            ("staging_id", event.id.to_string()),
        ]
    }

    async fn mark_published(&self, event_id: i64) -> Result<()> {
        sqlx::query("UPDATE cdc_staging_events SET published = TRUE WHERE id = $1")
            .bind(event_id)
            .execute(&self.pg_pool)
            .await?;

        Ok(())
    }

    async fn write_dlq_entry(
        &self,
        event: &StagingEvent,
        error_message: &str,
        error_class: &str,
    ) -> Result<()> {
        let payload = serde_json::json!({
            "event_type": event.event_type,
            "source_table": event.source_table,
            "batch_id": event.batch_id,
            "user_id": event.user_id,
            "workspace_id": event.workspace_id,
            "row_count": event.row_count,
            "min_created_at": event.min_created_at,
            "max_created_at": event.max_created_at,
            "staging_id": event.id,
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
                consumer_id
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(format!("staging-{}", event.id))
        .bind(&event.event_type)
        .bind(&event.source_table)
        .bind(&payload)
        .bind(error_message)
        .bind(error_class)
        .bind("staging-publisher") // Use distinct identifier for better DLQ traceability
        .execute(&self.pg_pool)
        .await?;

        Ok(())
    }
}
