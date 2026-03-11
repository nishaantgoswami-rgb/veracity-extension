//! Feed and subscription service operations.

use url::Url;
use uuid::Uuid;
use veracity_core::{
    ingestion::{RssFeedFetcher, WebScrapeFetcher},
    storage::Subscription as CoreSubscription,
    FeedFetcher, FeedItem,
};

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::Subscription;

/// Fetch and parse an RSS/Atom feed.
pub async fn fetch_feed(url: &str) -> ServiceResult<Vec<FeedItem>> {
    let parsed_url =
        Url::parse(url).map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", url, e)))?;

    let fetcher = RssFeedFetcher::new();
    let items = fetcher
        .fetch_feed(&parsed_url)
        .await
        .map_err(|e| ServiceError::FeedFetch(e.to_string()))?;

    tracing::info!(url = %parsed_url, item_count = items.len(), "Successfully fetched feed");
    Ok(items)
}

/// Fetch articles from a subscription using the appropriate method.
pub async fn fetch_subscription_articles(
    url: &str,
    subscription_type: &str,
) -> ServiceResult<Vec<FeedItem>> {
    let parsed_url =
        Url::parse(url).map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", url, e)))?;

    let items = match subscription_type {
        "web_scrape" | "WebScrape" => {
            tracing::info!(url = %parsed_url, "Fetching via web scraping");
            let fetcher = WebScrapeFetcher::new();
            fetcher
                .fetch_feed(&parsed_url)
                .await
                .map_err(|e| ServiceError::FeedFetch(e.to_string()))?
        }
        _ => {
            tracing::info!(url = %parsed_url, "Fetching via RSS");
            let fetcher = RssFeedFetcher::new();
            fetcher
                .fetch_feed(&parsed_url)
                .await
                .map_err(|e| ServiceError::FeedFetch(e.to_string()))?
        }
    };

    tracing::info!(
        url = %parsed_url,
        subscription_type = %subscription_type,
        item_count = items.len(),
        "Successfully fetched subscription articles"
    );
    Ok(items)
}

/// Refresh all active feeds and return the total number of new articles.
pub async fn refresh_all_feeds(state: &ServiceState) -> ServiceResult<usize> {
    let subscriptions = state
        .subscriptions
        .find_active()
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    let mut total_items = 0;
    for sub in &subscriptions {
        let sub_type = match sub.subscription_type {
            veracity_core::storage::SubscriptionType::Rss => "rss",
            veracity_core::storage::SubscriptionType::WebScrape => "web_scrape",
        };
        match fetch_subscription_articles(sub.feed_url.as_str(), sub_type).await {
            Ok(items) => {
                total_items += items.len();
                let _ = state.subscriptions.mark_fetched(sub.id).await;
            }
            Err(e) => {
                tracing::warn!(url = %sub.feed_url, error = %e, "Failed to refresh feed");
            }
        }
    }

    tracing::info!(total_items, "Refreshed all feeds");
    Ok(total_items)
}

/// Get all active subscriptions.
pub async fn get_subscriptions(state: &ServiceState) -> ServiceResult<Vec<Subscription>> {
    let subscriptions = state
        .subscriptions
        .find_active()
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(count = subscriptions.len(), "Loaded subscriptions");
    Ok(subscriptions.into_iter().map(Subscription::from).collect())
}

/// Add a new feed subscription.
pub async fn add_subscription(
    state: &ServiceState,
    url: &str,
    name: &str,
    source_type: Option<&str>,
    tags: Option<Vec<String>>,
) -> ServiceResult<Subscription> {
    let parsed_url =
        Url::parse(url).map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", url, e)))?;

    // Check if already subscribed
    if let Some(existing) = state
        .subscriptions
        .find_by_url(&parsed_url)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?
    {
        tracing::info!(url = %url, "Already subscribed to this feed");
        return Ok(Subscription::from(existing));
    }

    // Validate the feed works
    let fetcher = RssFeedFetcher::new();
    let _items = fetcher
        .fetch_feed(&parsed_url)
        .await
        .map_err(|e| ServiceError::FeedFetch(e.to_string()))?;

    // Create and save subscription
    let mut core_sub = CoreSubscription::new(
        parsed_url.clone(),
        name,
        source_type.unwrap_or("independent"),
    );
    core_sub.tags = tags.unwrap_or_default();

    state
        .subscriptions
        .save(&core_sub)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(url = %parsed_url, name = %name, id = %core_sub.id, "Added subscription");
    Ok(Subscription::from(core_sub))
}

/// Toggle a subscription's active state.
pub async fn toggle_subscription(
    state: &ServiceState,
    id: &str,
    is_active: bool,
) -> ServiceResult<bool> {
    let uuid = Uuid::parse_str(id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid subscription ID: {}", e)))?;

    let active = state
        .subscriptions
        .toggle_active(uuid, is_active)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(subscription_id = %id, is_active = %active, "Toggled subscription");
    Ok(active)
}

/// Remove a feed subscription.
pub async fn remove_subscription(state: &ServiceState, id: &str) -> ServiceResult<bool> {
    let uuid = Uuid::parse_str(id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid subscription ID: {}", e)))?;

    let deleted = state
        .subscriptions
        .delete(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    if deleted {
        tracing::info!(subscription_id = %id, "Removed subscription");
    } else {
        tracing::warn!(subscription_id = %id, "Subscription not found for deletion");
    }

    Ok(deleted)
}
