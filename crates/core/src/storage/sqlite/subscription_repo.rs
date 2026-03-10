//! SQLite implementation of the SubscriptionRepository trait.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::Row;
use url::Url;
use uuid::Uuid;

use crate::storage::traits::SubscriptionRepository;
use crate::storage::types::Subscription;
use crate::CoreResult;

use super::connection::SqlitePool;

/// SQLite-backed subscription repository.
pub struct SqliteSubscriptionRepository {
    pool: SqlitePool,
}

impl SqliteSubscriptionRepository {
    /// Create a new SQLite subscription repository.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SubscriptionRepository for SqliteSubscriptionRepository {
    async fn save(&self, subscription: &Subscription) -> CoreResult<()> {
        let tags_json = serde_json::to_string(&subscription.tags)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize tags: {e}")))?;

        let subscription_type_str = match subscription.subscription_type {
            crate::storage::SubscriptionType::Rss => "rss",
            crate::storage::SubscriptionType::WebScrape => "web_scrape",
        };

        sqlx::query(
            r#"
            INSERT INTO subscriptions (
                id, feed_url, name, subscription_type, source_type, journalist_name,
                tags, is_active, last_fetched, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
        )
        .bind(subscription.id.to_string())
        .bind(subscription.feed_url.as_str())
        .bind(&subscription.name)
        .bind(subscription_type_str)
        .bind(&subscription.source_type)
        .bind(&subscription.journalist_name)
        .bind(&tags_json)
        .bind(subscription.is_active)
        .bind(subscription.last_fetched.map(|dt| dt.to_rfc3339()))
        .bind(subscription.created_at.to_rfc3339())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to save subscription: {e}")))?;
        Ok(())
    }

    async fn update(&self, subscription: &Subscription) -> CoreResult<()> {
        let tags_json = serde_json::to_string(&subscription.tags)
            .map_err(|e| crate::CoreError::Storage(format!("Failed to serialize tags: {e}")))?;

        let subscription_type_str = match subscription.subscription_type {
            crate::storage::SubscriptionType::Rss => "rss",
            crate::storage::SubscriptionType::WebScrape => "web_scrape",
        };

        sqlx::query(
            r#"
            UPDATE subscriptions SET
                feed_url = ?, name = ?, subscription_type = ?, source_type = ?, journalist_name = ?,
                tags = ?, is_active = ?, last_fetched = ?
            WHERE id = ?
            "#,
        )
        .bind(subscription.feed_url.as_str())
        .bind(&subscription.name)
        .bind(subscription_type_str)
        .bind(&subscription.source_type)
        .bind(&subscription.journalist_name)
        .bind(&tags_json)
        .bind(subscription.is_active)
        .bind(subscription.last_fetched.map(|dt| dt.to_rfc3339()))
        .bind(subscription.id.to_string())
        .execute(self.pool.pool())
        .await
        .map_err(|e| crate::CoreError::Storage(format!("Failed to update subscription: {e}")))?;
        Ok(())
    }

    async fn find_by_id(&self, id: Uuid) -> CoreResult<Option<Subscription>> {
        let row = sqlx::query("SELECT * FROM subscriptions WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(self.pool.pool())
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to find subscription: {e}")))?;

        match row {
            Some(row) => Ok(Some(row_to_subscription(&row)?)),
            None => Ok(None),
        }
    }

    async fn find_by_url(&self, url: &Url) -> CoreResult<Option<Subscription>> {
        let row = sqlx::query("SELECT * FROM subscriptions WHERE feed_url = ?")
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
        let rows = sqlx::query("SELECT * FROM subscriptions WHERE is_active = 1 ORDER BY name ASC")
            .fetch_all(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to find active subscriptions: {e}"))
            })?;

        rows.iter().map(row_to_subscription).collect()
    }

    async fn find_by_source_type(&self, source_type: &str) -> CoreResult<Vec<Subscription>> {
        let rows =
            sqlx::query("SELECT * FROM subscriptions WHERE source_type = ? ORDER BY name ASC")
                .bind(source_type)
                .fetch_all(self.pool.pool())
                .await
                .map_err(|e| {
                    crate::CoreError::Storage(format!("Failed to find subscriptions by type: {e}"))
                })?;

        rows.iter().map(row_to_subscription).collect()
    }

    async fn delete(&self, id: Uuid) -> CoreResult<bool> {
        let result = sqlx::query("DELETE FROM subscriptions WHERE id = ?")
            .bind(id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to delete subscription: {e}"))
            })?;

        Ok(result.rows_affected() > 0)
    }

    async fn mark_fetched(&self, id: Uuid) -> CoreResult<()> {
        sqlx::query("UPDATE subscriptions SET last_fetched = ? WHERE id = ?")
            .bind(Utc::now().to_rfc3339())
            .bind(id.to_string())
            .execute(self.pool.pool())
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to mark subscription fetched: {e}"))
            })?;
        Ok(())
    }

    async fn toggle_active(&self, id: Uuid, is_active: bool) -> CoreResult<bool> {
        let result = sqlx::query("UPDATE subscriptions SET is_active = ? WHERE id = ?")
            .bind(is_active)
            .bind(id.to_string())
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

/// Convert a database row to a Subscription.
fn row_to_subscription(row: &sqlx::sqlite::SqliteRow) -> CoreResult<Subscription> {
    let id_str: String = row.get("id");
    let feed_url_str: String = row.get("feed_url");
    let tags_json: String = row.get("tags");
    let last_fetched_str: Option<String> = row.get("last_fetched");
    let created_at_str: String = row.get("created_at");

    let tags: Vec<String> = serde_json::from_str(&tags_json)
        .map_err(|e| crate::CoreError::Storage(format!("Failed to parse tags: {e}")))?;

    // Parse subscription_type with default fallback for existing data
    // Use try_get to handle databases without the column (pre-migration)
    let subscription_type_str: Option<String> = row.try_get("subscription_type").unwrap_or(None);
    let subscription_type = match subscription_type_str.as_deref() {
        Some("web_scrape") | Some("WebScrape") => crate::storage::SubscriptionType::WebScrape,
        _ => crate::storage::SubscriptionType::Rss, // Default for existing subscriptions
    };

    Ok(Subscription {
        id: Uuid::parse_str(&id_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid subscription UUID: {e}")))?,
        user_id: None,
        feed_url: Url::parse(&feed_url_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid feed URL: {e}")))?,
        name: row.get("name"),
        subscription_type,
        source_type: row.get("source_type"),
        journalist_name: row.get("journalist_name"),
        tags,
        is_active: row.get("is_active"),
        last_fetched: last_fetched_str
            .map(|s| DateTime::parse_from_rfc3339(&s))
            .transpose()
            .map_err(|e| crate::CoreError::Storage(format!("Invalid last_fetched: {e}")))?
            .map(|dt| dt.with_timezone(&Utc)),
        created_at: DateTime::parse_from_rfc3339(&created_at_str)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid created_at: {e}")))?
            .with_timezone(&Utc),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn setup() -> (SqlitePool, SqliteSubscriptionRepository) {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create pool");
        let repo = SqliteSubscriptionRepository::new(pool.clone());
        (pool, repo)
    }

    #[tokio::test]
    async fn test_save_and_find_subscription() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://example.substack.com/feed").unwrap();
        let mut sub = Subscription::new(url.clone(), "Example Blog", "substack");
        sub.journalist_name = Some("Jane Doe".to_string());
        sub.tags = vec!["politics".to_string(), "technology".to_string()];

        repo.save(&sub).await.expect("Failed to save subscription");

        let found = repo
            .find_by_id(sub.id)
            .await
            .expect("Failed to find subscription")
            .expect("Subscription not found");

        assert_eq!(found.id, sub.id);
        assert_eq!(found.feed_url, url);
        assert_eq!(found.name, "Example Blog");
        assert_eq!(found.source_type, "substack");
        assert_eq!(found.journalist_name, Some("Jane Doe".to_string()));
        assert_eq!(found.tags, vec!["politics", "technology"]);
        assert!(found.is_active);
    }

    #[tokio::test]
    async fn test_find_by_url() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://unique.substack.com/feed").unwrap();
        let sub = Subscription::new(url.clone(), "Unique Feed", "substack");

        repo.save(&sub).await.expect("Failed to save subscription");

        let found = repo
            .find_by_url(&url)
            .await
            .expect("Failed to find subscription")
            .expect("Subscription not found");

        assert_eq!(found.id, sub.id);
    }

    #[tokio::test]
    async fn test_find_active() {
        let (_pool, repo) = setup().await;

        // Create active subscriptions
        for i in 0..3 {
            let url = Url::parse(&format!("https://active-{i}.com/feed")).unwrap();
            let sub = Subscription::new(url, format!("Active {i}"), "independent");
            repo.save(&sub).await.unwrap();
        }

        // Create inactive subscription
        let url = Url::parse("https://inactive.com/feed").unwrap();
        let mut sub = Subscription::new(url, "Inactive", "independent");
        sub.is_active = false;
        repo.save(&sub).await.unwrap();

        let active = repo.find_active().await.unwrap();
        assert_eq!(active.len(), 3);
        assert!(active.iter().all(|s| s.is_active));
    }

    #[tokio::test]
    async fn test_find_by_source_type() {
        let (_pool, repo) = setup().await;

        let url1 = Url::parse("https://sub1.substack.com/feed").unwrap();
        let sub1 = Subscription::new(url1, "Substack 1", "substack");
        repo.save(&sub1).await.unwrap();

        let url2 = Url::parse("https://sub2.substack.com/feed").unwrap();
        let sub2 = Subscription::new(url2, "Substack 2", "substack");
        repo.save(&sub2).await.unwrap();

        let url3 = Url::parse("https://msm.com/feed").unwrap();
        let sub3 = Subscription::new(url3, "MSM Feed", "msm");
        repo.save(&sub3).await.unwrap();

        let substacks = repo.find_by_source_type("substack").await.unwrap();
        assert_eq!(substacks.len(), 2);
    }

    #[tokio::test]
    async fn test_mark_fetched() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://example.com/feed").unwrap();
        let sub = Subscription::new(url, "Test Feed", "independent");
        assert!(sub.last_fetched.is_none());

        repo.save(&sub).await.unwrap();
        repo.mark_fetched(sub.id).await.unwrap();

        let found = repo.find_by_id(sub.id).await.unwrap().unwrap();
        assert!(found.last_fetched.is_some());
    }

    #[tokio::test]
    async fn test_update_subscription() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://example.com/feed").unwrap();
        let mut sub = Subscription::new(url, "Original Name", "independent");
        repo.save(&sub).await.unwrap();

        sub.name = "Updated Name".to_string();
        sub.tags = vec!["news".to_string()];
        sub.is_active = false;

        repo.update(&sub).await.unwrap();

        let found = repo.find_by_id(sub.id).await.unwrap().unwrap();
        assert_eq!(found.name, "Updated Name");
        assert_eq!(found.tags, vec!["news"]);
        assert!(!found.is_active);
    }

    #[tokio::test]
    async fn test_delete_subscription() {
        let (_pool, repo) = setup().await;

        let url = Url::parse("https://to-delete.com/feed").unwrap();
        let sub = Subscription::new(url, "To Delete", "independent");
        repo.save(&sub).await.unwrap();

        let deleted = repo.delete(sub.id).await.unwrap();
        assert!(deleted);

        let found = repo.find_by_id(sub.id).await.unwrap();
        assert!(found.is_none());
    }
}
