//! Backfill scanner for initial sync and disaster recovery.
//!
//! Scans PostgreSQL tables in dependency order and publishes CDC events
//! to Redis Streams for processing by the main consumer.
//!
//! Table processing order (must follow insertion dependency):
//! 1. workspaces
//! 2. articles
//! 3. extracted_entities
//! 4. claims
//! 5. entity_links
//! 6. evidence_lifecycle_events

use std::sync::Arc;

use chrono::{DateTime, Utc};
use redis::aio::MultiplexedConnection;
use redis::AsyncCommands;
use sqlx::{PgPool, Row};
use tokio::sync::RwLock;

use crate::config::CdcConfig;
use crate::error::Result;

const BACKFILL_TABLES: &[&str] = &[
    "workspaces",
    "articles",
    "extracted_entities",
    "claims",
    "entity_links",
    "evidence_lifecycle_events",
];

pub struct BackfillScanner {
    pg_pool: PgPool,
    redis_conn: Arc<RwLock<MultiplexedConnection>>,
    config: CdcConfig,
}

impl BackfillScanner {
    pub fn new(
        pg_pool: PgPool,
        redis_conn: Arc<RwLock<MultiplexedConnection>>,
        config: CdcConfig,
    ) -> Self {
        Self {
            pg_pool,
            redis_conn,
            config,
        }
    }

    pub async fn run_full_backfill(&self) -> Result<()> {
        tracing::info!("Starting full backfill");

        for table in BACKFILL_TABLES {
            tracing::info!("Backfilling table: {}", table);

            let last_cursor = self.get_last_cursor(table).await?;
            let new_cursor = self.scan_table_with_pagination(table, last_cursor).await?;

            self.save_cursor(table, new_cursor).await?;
        }

        tracing::info!("Full backfill completed");
        Ok(())
    }

    /// Scan a table with cursor-based pagination until no more rows.
    async fn scan_table_with_pagination(
        &self,
        table: &str,
        mut last_cursor: Option<DateTime<Utc>>,
    ) -> Result<DateTime<Utc>> {
        let batch_size = self.config.backfill_batch_size as i64;

        loop {
            let new_cursor = self.scan_table(table, last_cursor, batch_size).await?;

            // If we got fewer rows than batch size, we're done
            if new_cursor == last_cursor.unwrap_or(DateTime::<Utc>::MIN_UTC) {
                break;
            }

            last_cursor = Some(new_cursor);

            tracing::debug!(
                "Backfill table {}: processed up to cursor {:?}",
                table,
                last_cursor
            );
        }

        Ok(last_cursor.unwrap_or(Utc::now()))
    }

    pub async fn scan_table(
        &self,
        table: &str,
        last_cursor: Option<DateTime<Utc>>,
        batch_size: i64,
    ) -> Result<DateTime<Utc>> {
        let query = match table {
            "workspaces" => {
                r#"
                SELECT id, user_id, name, description, created_at
                FROM workspaces
                WHERE created_at > $1
                ORDER BY created_at ASC
                LIMIT $2
                "#
            }
            "articles" => {
                r#"
                SELECT id, user_id, workspace_id, url, title, author, published_at, created_at
                FROM articles
                WHERE created_at > $1
                ORDER BY created_at ASC
                LIMIT $2
                "#
            }
            "extracted_entities" => {
                r#"
                SELECT id, user_id, workspace_id, entity_type, name, alias, description, created_at
                FROM extracted_entities
                WHERE created_at > $1
                ORDER BY created_at ASC
                LIMIT $2
                "#
            }
            "claims" => {
                r#"
                SELECT id, user_id, workspace_id, claim_text, claim_type, created_at
                FROM claims
                WHERE created_at > $1
                ORDER BY created_at ASC
                LIMIT $2
                "#
            }
            "entity_links" => {
                r#"
                SELECT id, user_id, workspace_id, link_type, subject_entity_id, object_entity_id, created_at
                FROM entity_links
                WHERE created_at > $1
                ORDER BY created_at ASC
                LIMIT $2
                "#
            }
            "evidence_lifecycle_events" => {
                r#"
                SELECT id, user_id, workspace_id, entity_id, from_state, to_state, reason, occurred_at, created_at
                FROM evidence_lifecycle_events
                WHERE created_at > $1
                ORDER BY created_at ASC
                LIMIT $2
                "#
            }
            _ => return Ok(Utc::now()),
        };

        let cursor = last_cursor.unwrap_or(chrono::DateTime::<Utc>::MIN_UTC);

        let rows = sqlx::query(query)
            .bind(cursor)
            .bind(batch_size)
            .fetch_all(&self.pg_pool)
            .await?;

        if rows.is_empty() {
            return Ok(cursor);
        }

        let mut last_time = cursor;

        for row in &rows {
            let created_at: DateTime<Utc> = row.get("created_at");
            if created_at > last_time {
                last_time = created_at;
            }

            let event = self.build_backfill_event(table, row).await?;
            self.publish_event(event).await?;
        }

        Ok(last_time)
    }

    async fn build_backfill_event(
        &self,
        table: &str,
        row: &sqlx::postgres::PgRow,
    ) -> Result<serde_json::Value> {
        let id: String = row.get("id");
        let user_id: String = row.get("user_id");
        let created_at: DateTime<Utc> = row.get("created_at");

        let workspace_id: Option<String> = row.try_get("workspace_id").ok();

        let event_type = match table {
            "workspaces" => "workspaces_inserted",
            "articles" => "articles_inserted",
            "extracted_entities" | "claims" | "entity_links" => "extraction_batch_ready",
            "evidence_lifecycle_events" => "lifecycle_transition",
            _ => "unknown",
        };

        Ok(serde_json::json!({
            "event_type": event_type,
            "source_table": table,
            "batch_id": uuid::Uuid::new_v4().to_string(),
            "user_id": user_id,
            "workspace_id": workspace_id,
            "row_count": 1,
            "min_created_at": created_at.to_rfc3339(),
            "max_created_at": created_at.to_rfc3339(),
            "staging_id": 0,
            "backfill": true,
        }))
    }

    async fn publish_event(&self, event: serde_json::Value) -> Result<()> {
        let fields: Vec<(&str, String)> = vec![
            (
                "event_type",
                event["event_type"].as_str().unwrap_or("").to_string(),
            ),
            (
                "source_table",
                event["source_table"].as_str().unwrap_or("").to_string(),
            ),
            (
                "batch_id",
                event["batch_id"].as_str().unwrap_or("").to_string(),
            ),
            (
                "user_id",
                event["user_id"].as_str().unwrap_or("").to_string(),
            ),
            (
                "workspace_id",
                event["workspace_id"].as_str().unwrap_or("").to_string(),
            ),
            (
                "row_count",
                event["row_count"].as_i64().unwrap_or(0).to_string(),
            ),
            (
                "min_created_at",
                event["min_created_at"].as_str().unwrap_or("").to_string(),
            ),
            (
                "max_created_at",
                event["max_created_at"].as_str().unwrap_or("").to_string(),
            ),
            (
                "staging_id",
                event["staging_id"].as_i64().unwrap_or(0).to_string(),
            ),
        ];

        let mut redis = self.redis_conn.write().await;
        redis
            .xadd::<_, _, _, _, ()>(&self.config.redis_stream_key, "*", &fields)
            .await?;

        Ok(())
    }

    async fn get_last_cursor(&self, table: &str) -> Result<Option<DateTime<Utc>>> {
        let row = sqlx::query("SELECT last_cursor FROM cdc_sync_cursors WHERE table_name = $1")
            .bind(table)
            .fetch_optional(&self.pg_pool)
            .await?;

        Ok(row.and_then(|r| r.get("last_cursor")))
    }

    async fn save_cursor(&self, table: &str, cursor: DateTime<Utc>) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO cdc_sync_cursors (table_name, last_cursor, updated_at)
            VALUES ($1, $2, NOW())
            ON CONFLICT (table_name) DO UPDATE SET last_cursor = $2, updated_at = NOW()
            "#,
        )
        .bind(table)
        .bind(cursor)
        .execute(&self.pg_pool)
        .await?;

        Ok(())
    }
}
