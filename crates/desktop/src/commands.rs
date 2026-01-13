//! Tauri command handlers for the Veracity desktop application.
//!
//! These commands bridge the frontend UI with the veracity-core business logic.
//! All commands are async and return serializable types that Tauri can handle.

use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;
use veracity_core::{
    discovery::{FeedCatalog, FeedFinder},
    ingestion::{RssFeedFetcher, WebContentScraper},
    CatalogEntry, Category, ContentScraper, FeedFetcher, FeedItem, ScrapedContent,
};

/// Error type for Tauri commands.
///
/// This wraps internal errors into a format that Tauri can serialize
/// and send to the frontend.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Feed fetch failed: {0}")]
    FeedFetch(String),

    #[error("Content scrape failed: {0}")]
    ContentScrape(String),

    #[error("Internal error: {0}")]
    #[allow(dead_code)] // Reserved for future use
    Internal(String),
}

// Implement Serialize for CommandError so Tauri can return it to the frontend
impl Serialize for CommandError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

/// Result type alias for Tauri commands
pub type CommandResult<T> = Result<T, CommandError>;

/// Subscription entry for a feed source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    /// Unique identifier
    pub id: String,
    /// Feed URL
    pub url: String,
    /// Human-readable title
    pub title: String,
    /// Optional description
    pub description: Option<String>,
    /// Whether the subscription is active
    pub active: bool,
}

/// Fetch and parse an RSS/Atom feed.
///
/// # Arguments
/// * `url` - The feed URL to fetch
///
/// # Returns
/// A vector of feed items on success, or an error message on failure.
#[tauri::command]
pub async fn fetch_feed(url: String) -> CommandResult<Vec<FeedItem>> {
    // Parse and validate the URL
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;

    // Create fetcher and fetch the feed
    let fetcher = RssFeedFetcher::new();
    let items = fetcher
        .fetch_feed(&parsed_url)
        .await
        .map_err(|e| CommandError::FeedFetch(e.to_string()))?;

    tracing::info!(
        url = %parsed_url,
        item_count = items.len(),
        "Successfully fetched feed"
    );

    Ok(items)
}

/// Scrape and extract readable content from a web page.
///
/// # Arguments
/// * `url` - The article URL to scrape
///
/// # Returns
/// Extracted content including title, text, and embedded links.
#[tauri::command]
pub async fn scrape_article(url: String) -> CommandResult<ScrapedContent> {
    // Parse and validate the URL
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;

    // Create scraper and scrape the content
    let scraper = WebContentScraper::new();

    // Verify URL is scrapeable
    if !scraper.is_scrapeable(&parsed_url) {
        return Err(CommandError::InvalidUrl(format!(
            "URL scheme not supported for scraping: {}",
            parsed_url.scheme()
        )));
    }

    let content = scraper
        .scrape(&parsed_url)
        .await
        .map_err(|e| CommandError::ContentScrape(e.to_string()))?;

    tracing::info!(
        url = %parsed_url,
        title = %content.title,
        word_count = content.word_count,
        "Successfully scraped article"
    );

    Ok(content)
}

/// Get all feed subscriptions.
///
/// # Returns
/// A vector of subscription entries. Currently returns placeholder data
/// until storage is implemented.
#[tauri::command]
pub async fn get_subscriptions() -> CommandResult<Vec<Subscription>> {
    // TODO: Implement actual storage retrieval
    // For now, return empty list as placeholder
    tracing::debug!("Fetching subscriptions (placeholder implementation)");

    Ok(vec![])
}

/// Add a new feed subscription.
///
/// # Arguments
/// * `url` - The feed URL to subscribe to
/// * `title` - Optional custom title for the subscription
///
/// # Returns
/// The created subscription entry on success.
#[tauri::command]
pub async fn add_subscription(url: String, title: Option<String>) -> CommandResult<Subscription> {
    // Validate URL
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;

    // Fetch feed to validate it works and get title if not provided
    let fetcher = RssFeedFetcher::new();
    let _items = fetcher
        .fetch_feed(&parsed_url)
        .await
        .map_err(|e| CommandError::FeedFetch(e.to_string()))?;

    // TODO: Actually persist the subscription
    let subscription = Subscription {
        id: Uuid::new_v4().to_string(),
        url: url.clone(),
        title: title.unwrap_or_else(|| parsed_url.host_str().unwrap_or("Unknown").to_string()),
        description: None,
        active: true,
    };

    tracing::info!(
        url = %parsed_url,
        title = %subscription.title,
        "Added subscription (placeholder - not persisted)"
    );

    Ok(subscription)
}

/// Remove a feed subscription.
///
/// # Arguments
/// * `id` - The subscription ID to remove
///
/// # Returns
/// `true` if removed successfully.
#[tauri::command]
pub async fn remove_subscription(id: String) -> CommandResult<bool> {
    // TODO: Implement actual storage deletion
    tracing::info!(subscription_id = %id, "Removing subscription (placeholder implementation)");

    Ok(true)
}

// ============================================================================
// Feed Discovery Commands
// ============================================================================

/// Search the curated feed catalog by name or keyword.
///
/// # Arguments
/// * `query` - Search query (source name, tag, description)
///
/// # Returns
/// Matching catalog entries
#[tauri::command]
pub async fn search_feeds(query: String) -> CommandResult<Vec<CatalogEntry>> {
    let catalog = FeedCatalog::new();
    let results = catalog.search(&query);
    
    tracing::debug!(query = %query, results = results.len(), "Feed catalog search");
    
    Ok(results.into_iter().cloned().collect())
}

/// Get all feeds in a category.
///
/// # Arguments
/// * `category` - Category name (wire_service, mainstream, independent, etc.)
///
/// # Returns
/// Catalog entries in that category
#[tauri::command]
pub async fn get_feeds_by_category(category: String) -> CommandResult<Vec<CatalogEntry>> {
    let catalog = FeedCatalog::new();
    
    let cat = match category.as_str() {
        "wire_service" => Category::WireService,
        "mainstream" => Category::Mainstream,
        "independent" => Category::Independent,
        "technology" => Category::Technology,
        "business" => Category::Business,
        "science" => Category::Science,
        "politics" => Category::Politics,
        "world" => Category::World,
        "newsletter" => Category::Newsletter,
        "government" => Category::Government,
        "fact_check" => Category::FactCheck,
        _ => return Ok(vec![]),
    };
    
    let results = catalog.by_category(cat);
    Ok(results.into_iter().cloned().collect())
}

/// Get featured/popular feeds.
///
/// # Returns
/// Featured catalog entries for discovery
#[tauri::command]
pub async fn get_featured_feeds() -> CommandResult<Vec<CatalogEntry>> {
    let catalog = FeedCatalog::new();
    let featured = catalog.featured();
    
    tracing::debug!(count = featured.len(), "Returning featured feeds");
    
    Ok(featured.into_iter().cloned().collect())
}

/// Get all available categories.
///
/// # Returns
/// List of category names and display names
#[tauri::command]
pub async fn get_categories() -> CommandResult<Vec<CategoryInfo>> {
    let categories: Vec<CategoryInfo> = Category::all()
        .iter()
        .map(|c| CategoryInfo {
            id: format!("{:?}", c).to_lowercase(),
            name: c.display_name().to_string(),
        })
        .collect();
    
    Ok(categories)
}

/// Category info for the frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryInfo {
    pub id: String,
    pub name: String,
}

/// Auto-discover RSS feeds from a website URL.
///
/// # Arguments
/// * `url` - Website URL to discover feeds from
///
/// # Returns
/// List of discovered feed URLs
#[tauri::command]
pub async fn discover_feeds(url: String) -> CommandResult<Vec<DiscoveredFeedInfo>> {
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;
    
    let finder = FeedFinder::new();
    let feeds = finder
        .discover(parsed_url.as_str())
        .await
        .map_err(|e| CommandError::FeedFetch(format!("Feed discovery failed: {}", e)))?;
    
    tracing::info!(url = %url, count = feeds.len(), "Discovered feeds");
    
    Ok(feeds
        .into_iter()
        .map(|f| DiscoveredFeedInfo {
            url: f.url,
            title: f.title,
            feed_type: f.feed_type,
        })
        .collect())
}

/// Discovered feed info for frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredFeedInfo {
    pub url: String,
    pub title: Option<String>,
    pub feed_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_error_serialization() {
        let error = CommandError::InvalidUrl("bad url".to_string());
        let serialized = serde_json::to_string(&error).unwrap();
        assert!(serialized.contains("Invalid URL"));
    }

    #[test]
    fn test_subscription_serialization() {
        let sub = Subscription {
            id: "test-id".to_string(),
            url: "https://example.com/feed".to_string(),
            title: "Test Feed".to_string(),
            description: Some("A test feed".to_string()),
            active: true,
        };

        let json = serde_json::to_string(&sub).unwrap();
        let deserialized: Subscription = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.id, sub.id);
        assert_eq!(deserialized.title, sub.title);
    }
}
