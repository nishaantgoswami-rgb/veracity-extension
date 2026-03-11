//! PostgreSQL implementation of the SubscriptionRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use url::Url;
use uuid::Uuid;

use crate::storage::traits::SubscriptionRepository;
use crate::storage::types::{Subscription, SubscriptionType};
use crate::CoreResult;

use super::connection::PgPool;

/// PostgreSQL-backed subscription repository.
pub struct PgSubscriptionRepository {
    pool: PgPool,
}

impl PgSubscriptionRepository {
    /// Create a new PostgreSQL subscription repository.
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SubscriptionRepository for PgSubscriptionRepository {
    async fn save(&self, subscription: &Subscription) -> CoreResult<()> {
        let tags_json = serde_json::to_value(&subscription.tags)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize tags: {e}")))?;

        let subscription_type_str = match subscription.subscription_type {
            SubscriptionType::Rss => "rss",
            SubscriptionType::WebScrape => "web_scrape",
        };

        sqlx::query(
            r#"
            INSERT INTO subscriptions (
                id, user_id, feed_url, name, subscription_type, source_type,
                journalist_name, tags, is_active, last_fetched, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
            "#,
        )
        .bind(subscription.id)
        .bind(subscription.user_id)
        .bind(subscription.feed_url.as_str())
        .bind(&subscription.name)
        .bind(subscription_type_str)
        .bind(&subscription.source_type)
        .bind(&subscription.journalist_name)
        .bind(&tags_json)
        .bind(subscription.is_active)
        .bind(subscription.last_fetched)
        .bind(subscription.created_at)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save subscription: {e}")))?;

        Ok(())
    }

    async fn update(&self, subscription: &Subscription) -> CoreResult<()> {
        let tags_json = serde_json::to_value(&subscription.tags)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize tags: {e}")))?;

        let subscription_type_str = match subscription.subscription_type {
            SubscriptionType::Rss => "rss",
            SubscriptionType::WebScrape => "web_scrape",
        };

        sqlx::query(
            r#"
            UPDATE subscriptions SET
                user_id = $1, feed_url = $2, name = $3, subscription_type = $4,
                source_type = $5, journalist_name = $6, tags = $7,
                is_active = $8, last_fetched = $9
            WHERE id = $10
            "#,
        )
        .bind(subscription.user_id)
        .bind(subscription.feed_url.as_str())
        .bind(&subscription.name)
        .bind(subscription_type_str)
        .bind(&subscription.source_type)
        .bind(&subscription.journalist_name)
        .bind(&tags_json)
        .bind(subscription.is_active)
        .bind(subscription.last_fetched)
        .bind(subscription.id)
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update subscription: {e}")))?;

        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Subscription>> {
        let row = sqlx::query("SELECT * FROM subscriptions WHERE id = $1")
            .bind(id)
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find subscription: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_subscription(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_url(&self, url: &Url) -> CoreResult<Option<Subscription>> {
        let row = sqlx::query("SELECT * FROM subscriptions WHERE feed_url = $1")
            .bind(url.as_str())
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to find subscription by URL: {e}"))
            })?;

        match row {
            Some(row) => Ok(Some(row_to_subscription(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_active(&self) -> CoreResult<Vec<Subscription>> {
        let rows =
            sqlx::query("SELECT * FROM subscriptions WHERE is_active = TRUE ORDER BY name ASC")
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!("Failed to find active subscriptions: {e}"))
                })?;

        rows.iter().map(row_to_subscription).collect()
    }

    async fn find_by_source_type(&self, source_type: &str) -> CoreResult<Vec<Subscription>> {
        let rows =
            sqlx::query("SELECT * FROM subscriptions WHERE source_type = $1 ORDER BY name ASC")
                .bind(source_type)
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!(
                        "Failed to find subscriptions by source type: {e}"
                    ))
                })?;

        rows.iter().map(row_to_subscription).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM subscriptions WHERE id = $1")
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to delete subscription: {e}"))
            })?;

        Ok(result.rows_affected() > 0)
    }

    async fn mark_fetched(&self, id: Uuid) -> CoreResult<()> {
        sqlx::query("UPDATE subscriptions SET last_fetched = $1 WHERE id = $2")
            .bind(Utc::now())
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to mark subscription fetched: {e}"))
            })?;

        Ok(())
    }

    async fn toggle_active(&self, id: Uuid, is_active: bool) -> CoreResult<bool> {
        let result = sqlx::query("UPDATE subscriptions SET is_active = $1 WHERE id = $2")
            .bind(is_active)
            .bind(id)
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to toggle subscription: {e}"))
            })?;

        if result.rows_affected() == 0 {
            return Err(crate::CoreError::Storage(format!(
                "Subscription {id} not found"
            )));
        }

        Ok(is_active)
    }
}

/// Convert a PostgreSQL row to a Subscription.
fn row_to_subscription(row: &sqlx::postgres::PgRow) -> CoreResult<Subscription> {
    let feed_url_str: String = row.get("feed_url");
    let tags_json: serde_json::Value = row.get("tags");

    let tags: Vec<String> = serde_json::from_value(tags_json).map_err(|e| {
        crate::CoreError::Storage(format!("Failed to parse subscription tags: {e}"))
    })?;

    let subscription_type_str: Option<String> = row.try_get("subscription_type").unwrap_or(None);
    let subscription_type = match subscription_type_str.as_deref() {
        Some("web_scrape") | Some("WebScrape") => SubscriptionType::WebScrape,
        _ => SubscriptionType::Rss,
    };

    Ok(Subscription {
        id: row.get("id"),
        user_id: row.get("user_id"),
        feed_url: Url::parse(&feed_url_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid feed URL: {e}")))?,
        name: row.get("name"),
        subscription_type,
        source_type: row.get("source_type"),
        journalist_name: row.get("journalist_name"),
        tags,
        is_active: row.get("is_active"),
        last_fetched: row.get::<Option<DateTime<Utc>>, _>("last_fetched"),
        created_at: row.get("created_at"),
    })
}
