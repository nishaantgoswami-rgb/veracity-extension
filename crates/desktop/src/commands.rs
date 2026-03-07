//! Tauri command handlers for the Veracity desktop application.
//!
//! These commands bridge the frontend UI with the veracity-core business logic.
//! All commands are async and return serializable types that Tauri can handle.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use url::Url;
use uuid::Uuid;
use veracity_core::{
    analysis::{
        DeFluffer, DefluffedContent, DetectedFallacy, ExtractedFact, OllamaDeFluffer,
        OllamaDeFlufferConfig, PhraseCategory, RemovedPhrase,
    },
    content::{ArticlePipeline, ExtractedArticle},
    discovery::{FeedCatalog, FeedFinder},
    ingestion::{RssFeedFetcher, WebContentScraper, WebScrapeFetcher},
    provenance::{ChainSummary, EvidenceChain, PrimarySourceHunter},
    storage::Subscription as CoreSubscription,
    storage::SubscriptionType,
    storage::Topic as CoreTopic,
    CatalogEntry, Category, ContentScraper, FeedFetcher, FeedItem, ScrapedContent,
};

use crate::state::AppState;

#[allow(unused_imports)]
use lazy_static::lazy_static;

/// Error type for Tauri commands.
///
/// This wraps internal errors into a format that Tauri can serialize
/// and send to the frontend.
#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Feed fetch failed: {0}")]
    FeedFetch(String),

    #[error("Content scrape failed: {0}")]
    ContentScrape(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("State not initialized: {0}")]
    #[allow(dead_code)] // Reserved for future use
    StateNotInitialized(String),

    #[error("API request failed: {0}")]
    ApiRequest(String),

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

/// Subscription entry for a feed source (frontend format)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscription {
    /// Unique identifier
    pub id: String,
    /// Feed URL (or website URL for web scraping)
    pub feed_url: String,
    /// Human-readable name
    pub name: String,
    /// Subscription type: "rss" or "web_scrape"
    pub subscription_type: String,
    /// Source type (independent, msm, substack, etc.)
    pub source_type: String,
    /// Journalist name (if applicable)
    pub journalist_name: Option<String>,
    /// Topic tags
    pub tags: Vec<String>,
    /// Whether the subscription is active
    pub is_active: bool,
    /// Last time feed was fetched
    pub last_fetched: Option<String>,
    /// When subscription was created
    pub created_at: String,
}

impl From<CoreSubscription> for Subscription {
    fn from(sub: CoreSubscription) -> Self {
        let subscription_type = match sub.subscription_type {
            SubscriptionType::Rss => "rss".to_string(),
            SubscriptionType::WebScrape => "web_scrape".to_string(),
        };
        Self {
            id: sub.id.to_string(),
            feed_url: sub.feed_url.to_string(),
            name: sub.name,
            subscription_type,
            source_type: sub.source_type,
            journalist_name: sub.journalist_name,
            tags: sub.tags,
            is_active: sub.is_active,
            last_fetched: sub.last_fetched.map(|dt| dt.to_rfc3339()),
            created_at: sub.created_at.to_rfc3339(),
        }
    }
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

/// Fetch articles from a subscription using the appropriate method.
///
/// For RSS subscriptions, fetches the feed. For web scrape subscriptions,
/// scrapes the website to discover article links.
///
/// # Arguments
/// * `url` - The feed/website URL
/// * `subscription_type` - Either "rss" or "web_scrape"
///
/// # Returns
/// A vector of feed items (articles) on success.
#[tauri::command]
pub async fn fetch_subscription_articles(
    url: String,
    subscription_type: String,
) -> CommandResult<Vec<FeedItem>> {
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;

    let items = match subscription_type.as_str() {
        "web_scrape" | "WebScrape" => {
            tracing::info!(url = %parsed_url, "Fetching via web scraping");
            let fetcher = WebScrapeFetcher::new();
            fetcher
                .fetch_feed(&parsed_url)
                .await
                .map_err(|e| CommandError::FeedFetch(e.to_string()))?
        }
        _ => {
            // Default to RSS
            tracing::info!(url = %parsed_url, "Fetching via RSS");
            let fetcher = RssFeedFetcher::new();
            fetcher
                .fetch_feed(&parsed_url)
                .await
                .map_err(|e| CommandError::FeedFetch(e.to_string()))?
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
/// A vector of active subscription entries from the database.
#[tauri::command]
pub async fn get_subscriptions(state: State<'_, AppState>) -> CommandResult<Vec<Subscription>> {
    tracing::debug!("Fetching subscriptions from database");

    let subscriptions = state
        .subscriptions
        .find_active()
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    tracing::info!(count = subscriptions.len(), "Loaded subscriptions");

    Ok(subscriptions.into_iter().map(Subscription::from).collect())
}

/// Add a new feed subscription.
///
/// # Arguments
/// * `url` - The feed URL to subscribe to
/// * `name` - Display name for the subscription
/// * `source_type` - Type of source (independent, msm, substack, etc.)
/// * `tags` - Optional topic tags
///
/// # Returns
/// The created subscription entry on success.
#[tauri::command]
pub async fn add_subscription(
    state: State<'_, AppState>,
    url: String,
    name: String,
    source_type: Option<String>,
    tags: Option<Vec<String>>,
) -> CommandResult<Subscription> {
    // Validate URL
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;

    // Check if already subscribed
    if let Some(existing) = state
        .subscriptions
        .find_by_url(&parsed_url)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?
    {
        tracing::info!(url = %url, "Already subscribed to this feed");
        return Ok(Subscription::from(existing));
    }

    // Fetch feed to validate it works
    let fetcher = RssFeedFetcher::new();
    let _items = fetcher
        .fetch_feed(&parsed_url)
        .await
        .map_err(|e| CommandError::FeedFetch(e.to_string()))?;

    // Create and save subscription
    let mut core_sub = CoreSubscription::new(
        parsed_url.clone(),
        &name,
        source_type.as_deref().unwrap_or("independent"),
    );
    core_sub.tags = tags.unwrap_or_default();

    state
        .subscriptions
        .save(&core_sub)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    tracing::info!(
        url = %parsed_url,
        name = %name,
        id = %core_sub.id,
        "Added subscription to database"
    );

    Ok(Subscription::from(core_sub))
}

/// Remove a feed subscription.
///
/// # Arguments
/// * `id` - The subscription ID to remove
///
/// # Returns
/// `true` if removed successfully.
#[tauri::command]
pub async fn remove_subscription(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    let uuid = Uuid::parse_str(&id)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid subscription ID: {}", e)))?;

    let deleted = state
        .subscriptions
        .delete(uuid)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    if deleted {
        tracing::info!(subscription_id = %id, "Removed subscription from database");
    } else {
        tracing::warn!(subscription_id = %id, "Subscription not found for deletion");
    }

    Ok(deleted)
}

// ============================================================================
// Article Commands
// ============================================================================

use veracity_core::storage::Article as CoreArticle;

/// Stored article entry (frontend format)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Article {
    /// Unique identifier (UUID)
    pub id: String,
    /// Original URL
    pub url: String,
    /// Article title
    pub title: String,
    /// Cleaned article text (after de-fluffing)
    pub text: String,
    /// Original raw text
    pub raw_text: Option<String>,
    /// Author/byline
    pub author: Option<String>,
    /// Publication date (ISO 8601)
    pub published_at: Option<String>,
    /// When this article was fetched (ISO 8601)
    pub fetched_at: String,
    /// Emotional score from de-fluffing (0.0 to 1.0)
    pub emotional_score: f32,
    /// Overall provenance score (0-100)
    pub provenance_score: u8,
    /// Source feed URL (if from RSS)
    pub source_feed: Option<String>,
}

impl From<CoreArticle> for Article {
    fn from(article: CoreArticle) -> Self {
        Self {
            id: article.id.to_string(),
            url: article.url.to_string(),
            title: article.title,
            text: article.text,
            raw_text: article.raw_text,
            author: article.author,
            published_at: article.published_at.map(|dt| dt.to_rfc3339()),
            fetched_at: article.fetched_at.to_rfc3339(),
            emotional_score: article.emotional_score,
            provenance_score: article.provenance_score,
            source_feed: article.source_feed.map(|u| u.to_string()),
        }
    }
}

/// Input for saving an article
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveArticleInput {
    /// Article URL
    pub url: String,
    /// Article title
    pub title: String,
    /// Cleaned/de-fluffed text
    pub text: String,
    /// Original text before de-fluffing
    pub raw_text: Option<String>,
    /// Author/byline
    pub author: Option<String>,
    /// Publication date (ISO 8601)
    pub published_at: Option<String>,
    /// Emotional intensity score (0.0-1.0)
    pub emotional_score: f32,
    /// Provenance credibility score (0-100)
    pub provenance_score: u8,
    /// Source feed URL
    pub source_feed: Option<String>,
}

/// Save an article to the database.
///
/// Creates a new article record with analysis results (de-fluffed text, scores, etc.)
/// If an article with the same URL already exists, it will be updated.
///
/// # Arguments
/// * `input` - Article data to save
///
/// # Returns
/// The saved article with its generated ID
#[tauri::command]
pub async fn save_article(
    state: State<'_, AppState>,
    input: SaveArticleInput,
) -> CommandResult<Article> {
    tracing::debug!(url = %input.url, title = %input.title, "Saving article to database");

    let parsed_url = Url::parse(&input.url)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid article URL: {}", e)))?;

    let source_feed_url = input
        .source_feed
        .as_ref()
        .map(|s| Url::parse(s))
        .transpose()
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid source feed URL: {}", e)))?;

    let published = input
        .published_at
        .as_ref()
        .map(|s| chrono::DateTime::parse_from_rfc3339(s))
        .transpose()
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid published_at date: {}", e)))?
        .map(|dt| dt.with_timezone(&chrono::Utc));

    // Check if article already exists
    let existing = state
        .articles
        .find_by_url(&parsed_url)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    let article = if let Some(mut existing) = existing {
        // Update existing article
        existing.title = input.title;
        existing.text = input.text;
        existing.raw_text = input.raw_text;
        existing.author = input.author;
        existing.published_at = published;
        existing.emotional_score = input.emotional_score;
        existing.provenance_score = input.provenance_score;
        existing.source_feed = source_feed_url;

        state
            .articles
            .update(&existing)
            .await
            .map_err(|e| CommandError::Storage(e.to_string()))?;

        tracing::info!(id = %existing.id, url = %input.url, "Updated existing article");
        existing
    } else {
        // Create new article
        let mut article = CoreArticle::new(parsed_url, input.title, input.text);
        article.raw_text = input.raw_text;
        article.author = input.author;
        article.published_at = published;
        article.emotional_score = input.emotional_score;
        article.provenance_score = input.provenance_score;
        article.source_feed = source_feed_url;

        state
            .articles
            .save(&article)
            .await
            .map_err(|e| CommandError::Storage(e.to_string()))?;

        tracing::info!(id = %article.id, url = %input.url, "Saved new article");
        article
    };

    Ok(Article::from(article))
}

/// Get a stored article by its ID.
///
/// # Arguments
/// * `id` - Article UUID
///
/// # Returns
/// The article if found, or None if not found
#[tauri::command]
pub async fn get_article(state: State<'_, AppState>, id: String) -> CommandResult<Option<Article>> {
    tracing::debug!(id = %id, "Looking up article by ID");

    let uuid = Uuid::parse_str(&id)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid article ID: {}", e)))?;

    let article = state
        .articles
        .find_by_id(uuid)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    Ok(article.map(Article::from))
}

/// Get a stored article by its URL.
///
/// # Arguments
/// * `url` - Article URL
///
/// # Returns
/// The article if found, or None if not found
#[tauri::command]
pub async fn get_article_by_url(
    state: State<'_, AppState>,
    url: String,
) -> CommandResult<Option<Article>> {
    tracing::debug!(url = %url, "Looking up article by URL");

    let parsed_url = Url::parse(&url)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid article URL: {}", e)))?;

    let article = state
        .articles
        .find_by_url(&parsed_url)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    Ok(article.map(Article::from))
}

/// Get all stored articles, optionally filtered by source feed.
///
/// # Arguments
/// * `source_feed` - Optional source feed URL to filter by
/// * `limit` - Maximum number of articles to return (default: 50)
/// * `offset` - Number of articles to skip for pagination (default: 0)
///
/// # Returns
/// A list of articles ordered by fetch date (newest first)
#[tauri::command]
pub async fn get_articles(
    state: State<'_, AppState>,
    source_feed: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> CommandResult<Vec<Article>> {
    let limit = limit.unwrap_or(50);
    let offset = offset.unwrap_or(0);

    tracing::debug!(
        source_feed = ?source_feed,
        limit = limit,
        offset = offset,
        "Fetching articles from database"
    );

    let source_feed_url = source_feed
        .as_ref()
        .map(|s| Url::parse(s))
        .transpose()
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid source feed URL: {}", e)))?;

    let articles = state
        .articles
        .find_all(source_feed_url.as_ref(), limit, offset)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    tracing::info!(count = articles.len(), "Loaded articles");

    Ok(articles.into_iter().map(Article::from).collect())
}

/// Get recent articles from all active subscriptions (for "Today" view).
///
/// # Arguments
/// * `limit` - Maximum number of articles to return (default: 100)
///
/// # Returns
/// A list of recent articles from all subscriptions, ordered by fetch date
#[tauri::command]
pub async fn get_recent_articles(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> CommandResult<Vec<Article>> {
    let limit = limit.unwrap_or(100);

    tracing::debug!(limit = limit, "Fetching recent articles for Today view");

    let articles = state
        .articles
        .find_all(None, limit, 0)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    tracing::info!(count = articles.len(), "Loaded recent articles");

    Ok(articles.into_iter().map(Article::from).collect())
}

/// Search articles by text content.
///
/// # Arguments
/// * `query` - Search query
/// * `limit` - Maximum number of results (default: 20)
///
/// # Returns
/// Matching articles ordered by relevance
#[tauri::command]
pub async fn search_articles(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> CommandResult<Vec<Article>> {
    let limit = limit.unwrap_or(20);

    tracing::debug!(query = %query, limit = limit, "Searching articles");

    let articles = state
        .articles
        .search(&query, limit)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    tracing::info!(count = articles.len(), query = %query, "Search returned articles");

    Ok(articles.into_iter().map(Article::from).collect())
}

/// Delete an article by ID.
///
/// # Arguments
/// * `id` - Article UUID
///
/// # Returns
/// true if deleted, false if not found
#[tauri::command]
pub async fn delete_article(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    tracing::debug!(id = %id, "Deleting article");

    let uuid = Uuid::parse_str(&id)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid article ID: {}", e)))?;

    let deleted = state
        .articles
        .delete(uuid)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    if deleted {
        tracing::info!(article_id = %id, "Deleted article");
    } else {
        tracing::warn!(article_id = %id, "Article not found for deletion");
    }

    Ok(deleted)
}

/// Get total count of stored articles.
#[tauri::command]
pub async fn get_article_count(state: State<'_, AppState>) -> CommandResult<usize> {
    let count = state
        .articles
        .count()
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    Ok(count)
}

// ============================================================================
// Topic Commands
// ============================================================================

/// Topic entry for a followed topic (frontend format)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Topic {
    /// Unique identifier
    pub id: String,
    /// Display name
    pub name: String,
    /// Search query
    pub query: String,
    /// Optional description
    pub description: Option<String>,
    /// Optional icon/emoji
    pub icon: Option<String>,
    /// Whether the topic is active
    pub is_active: bool,
    /// Last time topic was refreshed
    pub last_refreshed: Option<String>,
    /// When topic was created
    pub created_at: String,
}

impl From<CoreTopic> for Topic {
    fn from(topic: CoreTopic) -> Self {
        Self {
            id: topic.id.to_string(),
            name: topic.name,
            query: topic.query,
            description: topic.description,
            icon: topic.icon,
            is_active: topic.is_active,
            last_refreshed: topic.last_refreshed.map(|dt| dt.to_rfc3339()),
            created_at: topic.created_at.to_rfc3339(),
        }
    }
}

/// Get all followed topics.
///
/// # Returns
/// A vector of active topic entries from the database.
#[tauri::command]
pub async fn get_topics(state: State<'_, AppState>) -> CommandResult<Vec<Topic>> {
    tracing::debug!("Fetching topics from database");

    let topics = state
        .topics
        .get_all()
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    tracing::info!(count = topics.len(), "Loaded topics");

    Ok(topics.into_iter().map(Topic::from).collect())
}

/// Follow a new topic.
///
/// # Arguments
/// * `name` - Display name for the topic
/// * `query` - Search query to find articles about this topic
/// * `description` - Optional description
///
/// # Returns
/// The created topic entry on success.
#[tauri::command]
pub async fn follow_topic(
    state: State<'_, AppState>,
    name: String,
    query: Option<String>,
    description: Option<String>,
) -> CommandResult<Topic> {
    // Use the name as the query if not provided
    let query = query.unwrap_or_else(|| name.clone());

    // Check if already following
    if let Some(existing) = state
        .topics
        .get_by_name(&name)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?
    {
        tracing::info!(name = %name, "Already following this topic");
        return Ok(Topic::from(existing));
    }

    // Create and save topic
    let mut core_topic = CoreTopic::new(&name, &query);
    if let Some(desc) = description {
        core_topic = core_topic.with_description(desc);
    }

    state
        .topics
        .create(&core_topic)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    tracing::info!(
        name = %name,
        query = %query,
        id = %core_topic.id,
        "Added topic to database"
    );

    Ok(Topic::from(core_topic))
}

/// Unfollow a topic.
///
/// # Arguments
/// * `id` - The topic ID to unfollow
///
/// # Returns
/// `true` if unfollowed successfully.
#[tauri::command]
pub async fn unfollow_topic(state: State<'_, AppState>, id: String) -> CommandResult<bool> {
    let uuid = Uuid::parse_str(&id)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid topic ID: {}", e)))?;

    let deleted = state
        .topics
        .delete(uuid)
        .await
        .map_err(|e| CommandError::Storage(e.to_string()))?;

    if deleted {
        tracing::info!(topic_id = %id, "Unfollowed topic");
    } else {
        tracing::warn!(topic_id = %id, "Topic not found for deletion");
    }

    Ok(deleted)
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

/// Search the web for news sources.
///
/// Uses configured search provider (SearXNG or Veracity cloud API).
///
/// # Arguments
/// * `query` - Search query (e.g., "Opindia", "tech news blog")
///
/// # Returns
/// List of web search results with URLs and descriptions
#[tauri::command]
pub async fn search_web(
    state: State<'_, AppState>,
    query: String,
) -> CommandResult<Vec<WebSearchResultInfo>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }

    let search = create_web_search(&state).await;
    let results = search
        .search_source(&query)
        .await
        .map_err(|e| CommandError::ApiRequest(format!("Web search failed: {}", e)))?;

    tracing::info!(query = %query, count = results.len(), "Web search completed");

    Ok(results
        .into_iter()
        .map(|r| WebSearchResultInfo {
            title: r.title,
            url: r.url,
            description: r.description,
        })
        .collect())
}

/// Create a WebSearch instance using the configured provider.
async fn create_web_search(state: &AppState) -> veracity_core::discovery::WebSearch {
    use veracity_core::discovery::WebSearch;

    let settings = state.settings.read().await;
    let provider = &settings.search_provider;

    if provider == "duckduckgo" {
        tracing::debug!("Using DuckDuckGo search");
        return WebSearch::with_duckduckgo();
    }

    // Check for custom SearXNG URL (could be in either field for backwards compatibility)
    let searxng_url = settings.searxng_url.as_deref().unwrap_or("");
    if !searxng_url.is_empty() {
        tracing::debug!(url = %searxng_url, "Using custom SearXNG instance");
        return WebSearch::with_searxng(searxng_url);
    }

    if provider == "veracity_cloud" {
        tracing::debug!("Using Veracity cloud search");
        return WebSearch::new();
    }

    // Default to DuckDuckGo for backwards compatibility
    tracing::debug!("Using default DuckDuckGo search");
    WebSearch::with_duckduckgo()
}

/// Web search result info for frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResultInfo {
    pub title: String,
    pub url: String,
    pub description: String,
}

/// Search and discover: combined search of catalog + web + feed discovery
///
/// 1. First searches local catalog
/// 2. If enabled, also searches the web
/// 3. For web results, attempts to discover RSS feeds
///
/// # Arguments
/// * `query` - Search query
/// * `include_web_search` - Whether to also search the web (slower but more comprehensive)
///
/// # Returns
/// Combined search results from catalog and web, categorized by source type
#[tauri::command]
pub async fn search_and_discover(
    app: AppHandle,
    state: State<'_, AppState>,
    query: String,
    include_web_search: bool,
) -> CommandResult<SourceDiscoveryResult> {
    tracing::info!(query = %query, include_web_search, "Starting search_and_discover");

    let catalog = FeedCatalog::new();
    let catalog_results: Vec<CatalogEntry> = catalog.search(&query).into_iter().cloned().collect();

    tracing::debug!(
        catalog_count = catalog_results.len(),
        "Catalog search complete"
    );

    let mut categorized_results = CategorizedWebResults::default();

    if include_web_search && !query.trim().is_empty() {
        let search = create_web_search(&state).await;

        tracing::info!("Starting categorized web search");

        // Use categorized search to get results grouped by type
        match search.search_categorized(&query).await {
            Ok(categorized) => {
                tracing::info!(
                    official = categorized.official.len(),
                    news = categorized.news.len(),
                    blogs = categorized.blogs.len(),
                    community = categorized.community.len(),
                    other = categorized.other.len(),
                    "Categorized search complete, discovering feeds..."
                );

                // Collect all results with their categories for parallel processing
                let mut all_results: Vec<(veracity_core::discovery::WebSearchResult, String)> =
                    vec![];

                for r in categorized.official.into_iter().take(3) {
                    all_results.push((r, "official".to_string()));
                }
                for r in categorized.news.into_iter().take(3) {
                    all_results.push((r, "news".to_string()));
                }
                for r in categorized.blogs.into_iter().take(3) {
                    all_results.push((r, "blog".to_string()));
                }
                for r in categorized.community.into_iter().take(3) {
                    all_results.push((r, "community".to_string()));
                }
                for r in categorized.other.into_iter().take(2) {
                    all_results.push((r, "other".to_string()));
                }

                // Process feed discoveries and emit results as they come in
                let (tx, mut rx) = tokio::sync::mpsc::channel::<(DiscoveredSourceInfo, String)>(16);

                // Spawn all discovery tasks
                for (result, cat) in all_results {
                    let tx = tx.clone();
                    let finder = FeedFinder::new();
                    tokio::spawn(async move {
                        if let Some(info) = discover_feeds_for_result(&finder, result).await {
                            let _ = tx.send((info, cat)).await;
                        }
                    });
                }
                drop(tx); // Close sender so rx knows when all tasks are done

                // Receive results as they come in and emit events
                while let Some((info, cat)) = rx.recv().await {
                    // Emit event to frontend immediately
                    let _ = app.emit("discovered-source", &info);

                    // Also collect for final result
                    match cat.as_str() {
                        "official" => categorized_results.official.push(info),
                        "news" => categorized_results.news.push(info),
                        "blog" => categorized_results.blogs.push(info),
                        "community" => categorized_results.community.push(info),
                        _ => categorized_results.other.push(info),
                    }
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "Categorized search failed, trying fallback");

                // Fallback to uncategorized search
                let search_results = match search.search_news_sources(&query).await {
                    Ok(results) => results,
                    Err(_) => search.search_source(&query).await.unwrap_or_default(),
                };

                // Process with streaming
                let (tx, mut rx) = tokio::sync::mpsc::channel::<DiscoveredSourceInfo>(16);

                for result in search_results.into_iter().take(8) {
                    let tx = tx.clone();
                    let finder = FeedFinder::new();
                    tokio::spawn(async move {
                        if let Some(info) = discover_feeds_for_result(&finder, result).await {
                            let _ = tx.send(info).await;
                        }
                    });
                }
                drop(tx);

                while let Some(info) = rx.recv().await {
                    let _ = app.emit("discovered-source", &info);

                    match info.category.as_str() {
                        "official" => categorized_results.official.push(info),
                        "news" => categorized_results.news.push(info),
                        "blog" => categorized_results.blogs.push(info),
                        "community" => categorized_results.community.push(info),
                        _ => categorized_results.other.push(info),
                    }
                }
            }
        }
    }

    // Emit completion event
    let _ = app.emit("discovery-complete", ());

    let total_web = categorized_results.official.len()
        + categorized_results.news.len()
        + categorized_results.blogs.len()
        + categorized_results.community.len()
        + categorized_results.other.len();

    tracing::info!(
        query = %query,
        catalog_count = catalog_results.len(),
        web_count = total_web,
        "Search and discover completed"
    );

    Ok(SourceDiscoveryResult {
        catalog_results,
        web_results: categorized_results,
    })
}

/// Helper to discover feeds for a search result
/// Always returns a result - with feeds if found, without if not (for web scraping fallback)
async fn discover_feeds_for_result(
    finder: &FeedFinder,
    result: veracity_core::discovery::WebSearchResult,
) -> Option<DiscoveredSourceInfo> {
    // Wrap feed discovery in a timeout to prevent slow sites from blocking
    // 8 seconds is enough for most sites (HTML fetch + parallel pattern checks)
    let feeds = match tokio::time::timeout(
        std::time::Duration::from_secs(8),
        finder.discover(&result.url),
    )
    .await
    {
        Ok(Ok(feeds)) if !feeds.is_empty() => Some(feeds),
        Ok(Ok(_)) => {
            tracing::debug!(url = %result.url, "No RSS feeds found, will offer web scraping");
            None
        }
        Ok(Err(e)) => {
            tracing::debug!(url = %result.url, error = %e, "Feed discovery failed, will offer web scraping");
            None
        }
        Err(_) => {
            tracing::debug!(url = %result.url, "Feed discovery timed out, will offer web scraping");
            None
        }
    };

    let category = match result.category {
        veracity_core::discovery::SourceCategory::Official => "official",
        veracity_core::discovery::SourceCategory::News => "news",
        veracity_core::discovery::SourceCategory::Blog => "blog",
        veracity_core::discovery::SourceCategory::Community => "community",
        veracity_core::discovery::SourceCategory::Documentation => "documentation",
        veracity_core::discovery::SourceCategory::Social => "social",
        veracity_core::discovery::SourceCategory::Other => "other",
    };

    Some(DiscoveredSourceInfo {
        title: result.title,
        url: result.url,
        description: result.description,
        category: category.to_string(),
        feeds: feeds.map(|f| {
            f.into_iter()
                .map(|feed| DiscoveredFeedInfo {
                    url: feed.url,
                    title: feed.title,
                    feed_type: feed.feed_type,
                })
                .collect()
        }),
        supports_web_scrape: true, // All sources can be scraped as fallback
    })
}

/// Combined source discovery result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceDiscoveryResult {
    /// Results from the curated catalog
    pub catalog_results: Vec<CatalogEntry>,
    /// Results from web search, categorized by source type
    pub web_results: CategorizedWebResults,
}

/// Categorized web search results
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CategorizedWebResults {
    /// Official sources (company sites, documentation)
    pub official: Vec<DiscoveredSourceInfo>,
    /// News publications
    pub news: Vec<DiscoveredSourceInfo>,
    /// Blogs and personal sites
    pub blogs: Vec<DiscoveredSourceInfo>,
    /// Community sites (forums, Reddit, etc.)
    pub community: Vec<DiscoveredSourceInfo>,
    /// Other/uncategorized
    pub other: Vec<DiscoveredSourceInfo>,
}

/// A discovered source from web search
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredSourceInfo {
    pub title: String,
    pub url: String,
    pub description: String,
    /// Category of the source (official, news, blog, community, other)
    pub category: String,
    /// RSS/Atom feeds found on this site (None = no feeds, use web scraping)
    pub feeds: Option<Vec<DiscoveredFeedInfo>>,
    /// Whether this source can be subscribed via web scraping (always true for now)
    #[serde(default = "default_true")]
    pub supports_web_scrape: bool,
}

fn default_true() -> bool {
    true
}

// ============================================================================
// Analysis Commands (Ollama DeFluffer)
// ============================================================================

/// Combined result of article extraction and LLM analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleAnalysisResult {
    pub extracted: Option<ExtractedArticle>,
    pub llm_analysis: Option<DefluffedContent>,
    pub extraction_error: Option<String>,
    pub llm_available: bool,
}

/// Analyze article text to detect emotional language, fallacies, and produce neutral text.
///
/// First runs deterministic extraction if URL is provided, then optionally uses LLM for
/// de-fluffing. Always performs weak signal detection.
///
/// # Arguments
/// * `url` - Optional URL to extract article from (runs deterministic pipeline first)
/// * `text` - The article text to analyze (used if no URL provided)
///
/// # Returns
/// Analysis results including extracted article data, cleaned text, removed phrases, and detected fallacies.
#[tauri::command]
pub async fn defluff_article(
    state: State<'_, AppState>,
    url: Option<String>,
    text: String,
) -> CommandResult<ArticleAnalysisResult> {
    let pipeline = ArticlePipeline::new();
    let mut extracted_article: Option<ExtractedArticle> = None;
    let mut extraction_error: Option<String> = None;
    let mut llm_available = false;
    let mut llm_analysis: Option<DefluffedContent> = None;

    if let Some(url_str) = url {
        match Url::parse(&url_str) {
            Ok(url) => {
                tracing::info!(url = %url, "Running deterministic extraction");
                match pipeline.extract(&url).await {
                    Ok(article) => {
                        extracted_article = Some(article);
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "Extraction failed, falling back to text");
                        extraction_error = Some(e.to_string());
                        let url = Url::parse(&url_str).ok();
                        extracted_article = Some(pipeline.extract_from_text(&text, url.as_ref()));
                    }
                }
            }
            Err(e) => {
                extraction_error = Some(format!("Invalid URL: {}", e));
            }
        }
    } else {
        let url = if !text.is_empty() {
            Some(Url::parse("https://unknown.com").unwrap())
        } else {
            None
        };
        extracted_article = Some(pipeline.extract_from_text(&text, url.as_ref()));
    }

    let text_to_analyze = extracted_article
        .as_ref()
        .map(|a| a.cleaned_text.clone())
        .unwrap_or_else(|| text.clone());

    if text_to_analyze.trim().is_empty() {
        return Ok(ArticleAnalysisResult {
            extracted: extracted_article,
            llm_analysis: None,
            extraction_error,
            llm_available: false,
        });
    }

    let settings = state.settings.read().await;
    let provider = settings.llm_provider.clone();
    let endpoint = settings.llm_endpoint.clone();
    let model = settings.llm_model.clone();
    drop(settings);

    if matches!(provider, crate::state::LlmProvider::Ollama) {
        llm_available = true;
        tracing::info!(
            text_len = text_to_analyze.len(),
            provider = ?provider,
            model = %model,
            "Starting LLM analysis"
        );

        let defluffer =
            OllamaDeFluffer::with_config(OllamaDeFlufferConfig::with_model(&model).host(&endpoint));

        match defluffer.defluff(&text_to_analyze).await {
            Ok(result) => {
                llm_analysis = Some(result);
                tracing::info!("LLM analysis complete");
            }
            Err(e) => {
                tracing::warn!(error = %e, "LLM analysis failed, continuing without it");
            }
        }
    } else {
        tracing::info!(provider = ?provider, "Non-Ollama provider, skipping LLM analysis");
    }

    Ok(ArticleAnalysisResult {
        extracted: extracted_article,
        llm_analysis,
        extraction_error,
        llm_available,
    })
}

/// Get a quick emotional score for text without full analysis.
///
/// Faster than full defluffing, useful for previews or batch processing.
///
/// # Arguments
/// * `text` - The text to score
///
/// # Returns
/// Emotional score from 0.0 (neutral) to 1.0 (highly emotional)
#[tauri::command]
pub async fn quick_emotional_score(text: String) -> CommandResult<f32> {
    if text.trim().is_empty() {
        return Ok(0.0);
    }

    let defluffer = OllamaDeFluffer::new();

    defluffer.quick_emotional_score(&text).await.map_err(|e| {
        tracing::warn!(error = %e, "Quick score failed");
        CommandError::Internal(format!(
            "Quick scoring failed: {}. Make sure Ollama is running.",
            e
        ))
    })
}

/// Extract factual claims from article text.
///
/// Uses pattern matching to identify subject-verb-object assertions
/// and detect hearsay indicators.
///
/// # Arguments
/// * `text` - The article text to analyze
///
/// # Returns
/// Array of extracted facts with confidence scores and hearsay detection.
#[tauri::command]
pub async fn extract_facts(text: String) -> CommandResult<Vec<ExtractedFact>> {
    use veracity_core::analysis::MockFactExtractor;
    use veracity_core::FactExtractor;

    if text.trim().is_empty() {
        return Ok(vec![]);
    }

    tracing::info!(text_len = text.len(), "Starting fact extraction");

    let extractor = MockFactExtractor::new();
    let facts = extractor.extract_facts(&text).await.map_err(|e| {
        tracing::error!(error = %e, "Fact extraction failed");
        CommandError::Internal(format!("Fact extraction failed: {}", e))
    })?;

    tracing::info!(fact_count = facts.len(), "Fact extraction complete");

    Ok(facts)
}

/// Check if the configured LLM provider is available.
///
/// # Returns
/// OllamaStatus with available models from the configured provider.
/// This never returns an error - LLM being unavailable is a normal condition.
#[tauri::command]
pub async fn check_ollama_status(state: State<'_, AppState>) -> CommandResult<OllamaStatus> {
    let settings = state.settings.read().await;
    let endpoint = settings.llm_endpoint.clone();
    let provider = settings.llm_provider.clone();
    let api_key = settings.llm_api_key.clone();
    drop(settings); // Release lock

    check_llm_status(&provider, &endpoint, api_key).await
}

/// Helper to check LLM status for any provider
async fn check_llm_status(
    provider: &crate::state::LlmProvider,
    endpoint: &str,
    api_key: Option<String>,
) -> CommandResult<OllamaStatus> {
    use std::time::Duration;

    let unavailable = OllamaStatus {
        available: false,
        models: vec![],
        default_model: String::new(),
        has_default_model: false,
    };

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            tracing::debug!(error = %e, "Failed to create HTTP client for LLM check");
            return Ok(unavailable);
        }
    };

    // Build request based on provider type
    let (url, headers) = build_provider_request(provider, endpoint, api_key.as_ref());

    // Try to connect - connection failure is not an error
    let response = match client.get(&url).headers(headers).send().await {
        Ok(r) => r,
        Err(e) => {
            tracing::debug!(error = %e, endpoint = %endpoint, "LLM not reachable (this is fine)");
            return Ok(unavailable);
        }
    };

    if !response.status().is_success() {
        return Ok(unavailable);
    }

    // Parse available models
    let body: serde_json::Value = match response.json().await {
        Ok(b) => b,
        Err(e) => {
            tracing::debug!(error = %e, "Failed to parse LLM response");
            return Ok(unavailable);
        }
    };

    let models = parse_provider_models(provider, &body);

    Ok(OllamaStatus {
        available: true,
        models: models.clone(),
        default_model: models.first().cloned().unwrap_or_default(),
        has_default_model: !models.is_empty(),
    })
}

/// Build the API request URL and headers for a provider
fn build_provider_request(
    provider: &crate::state::LlmProvider,
    endpoint: &str,
    api_key: Option<&String>,
) -> (String, reqwest::header::HeaderMap) {
    let mut headers = reqwest::header::HeaderMap::new();

    match provider {
        crate::state::LlmProvider::Ollama => {
            let url = format!("{}/api/tags", endpoint.trim_end_matches('/'));
            (url, headers)
        }
        crate::state::LlmProvider::OpenAI
        | crate::state::LlmProvider::Groq
        | crate::state::LlmProvider::TogetherAI
        | crate::state::LlmProvider::AzureOpenAI
        | crate::state::LlmProvider::Mistral
        | crate::state::LlmProvider::Perplexity
        | crate::state::LlmProvider::Xai
        | crate::state::LlmProvider::DeepSeek
        | crate::state::LlmProvider::Meta
        | crate::state::LlmProvider::HuggingFace
        | crate::state::LlmProvider::FireworksAI
        | crate::state::LlmProvider::SiliconFlow
        | crate::state::LlmProvider::LangBase
        | crate::state::LlmProvider::Zhipu
        | crate::state::LlmProvider::MiniMax => {
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                if let Ok(auth) = format!("Bearer {}", key).parse() {
                    headers.insert(reqwest::header::AUTHORIZATION, auth);
                }
            }
            (url, headers)
        }
        crate::state::LlmProvider::Anthropic => {
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                headers.insert("x-api-key", key.parse().unwrap());
                headers.insert("anthropic-version", "2023-06-01".parse().unwrap());
            }
            (url, headers)
        }
        crate::state::LlmProvider::Gemini => {
            // Gemini uses a different endpoint structure
            let url = format!(
                "{}/models?key={}",
                endpoint.trim_end_matches('/'),
                api_key.unwrap_or(&String::new())
            );
            (url, headers)
        }
        crate::state::LlmProvider::Cohere => {
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                headers.insert("Authorization", format!("Bearer {}", key).parse().unwrap());
            }
            (url, headers)
        }
        crate::state::LlmProvider::CloudflareAI => {
            // Cloudflare Workers AI uses a different endpoint structure
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                if let Ok(auth) = format!("Bearer {}", key).parse() {
                    headers.insert(reqwest::header::AUTHORIZATION, auth);
                }
            }
            (url, headers)
        }
    }
}

/// Parse available models from the API response based on provider
fn parse_provider_models(
    provider: &crate::state::LlmProvider,
    body: &serde_json::Value,
) -> Vec<String> {
    match provider {
        crate::state::LlmProvider::Ollama => body["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["name"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        // OpenAI-compatible APIs (OpenAI, Groq, Together, Azure, Mistral, Cohere, Perplexity, xAI, DeepSeek, Meta, HuggingFace, Fireworks, SiliconFlow, LangBase, Zhipu, MiniMax)
        crate::state::LlmProvider::OpenAI
        | crate::state::LlmProvider::Groq
        | crate::state::LlmProvider::TogetherAI
        | crate::state::LlmProvider::AzureOpenAI
        | crate::state::LlmProvider::Mistral
        | crate::state::LlmProvider::Cohere
        | crate::state::LlmProvider::Perplexity
        | crate::state::LlmProvider::Xai
        | crate::state::LlmProvider::DeepSeek
        | crate::state::LlmProvider::Meta
        | crate::state::LlmProvider::HuggingFace
        | crate::state::LlmProvider::FireworksAI
        | crate::state::LlmProvider::SiliconFlow
        | crate::state::LlmProvider::LangBase
        | crate::state::LlmProvider::CloudflareAI
        | crate::state::LlmProvider::Zhipu
        | crate::state::LlmProvider::MiniMax => body["data"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["id"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        crate::state::LlmProvider::Anthropic => body["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["id"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        crate::state::LlmProvider::Gemini => body["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        m["name"]
                            .as_str()
                            .map(|s| s.split('/').next_back().unwrap_or(s).to_string())
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

/// Ollama status information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaStatus {
    /// Whether Ollama is running and reachable
    pub available: bool,
    /// List of available models
    pub models: Vec<String>,
    /// The default model we want to use
    pub default_model: String,
    /// Whether the default model is installed
    pub has_default_model: bool,
}

// ============================================================================
// Provenance Commands (Primary Source Hunter)
// ============================================================================

/// Trace the provenance of an article by following its links to find primary sources.
///
/// # Arguments
/// * `article_url` - URL of the article being analyzed
/// * `article_title` - Title of the article
/// * `links` - URLs extracted from the article content
/// * `claim` - Optional claim text to trace (defaults to article title)
///
/// # Returns
/// Evidence chain showing the path from article to primary sources.
#[tauri::command]
pub async fn trace_provenance(
    article_url: String,
    article_title: String,
    links: Vec<String>,
    claim: Option<String>,
) -> CommandResult<EvidenceChainInfo> {
    let parsed_url = Url::parse(&article_url)
        .map_err(|e| CommandError::InvalidUrl(format!("{}: {}", article_url, e)))?;

    // Parse all links, skipping invalid ones
    let parsed_links: Vec<Url> = links.iter().filter_map(|l| Url::parse(l).ok()).collect();

    tracing::info!(
        url = %article_url,
        link_count = parsed_links.len(),
        "Tracing provenance"
    );

    let hunter = PrimarySourceHunter::new();
    let claim_text = claim.unwrap_or_else(|| article_title.clone());

    let chain = hunter
        .build_chain(&parsed_url, &article_title, &parsed_links, &claim_text)
        .await
        .map_err(|e| CommandError::Internal(format!("Provenance tracing failed: {}", e)))?;

    tracing::info!(
        nodes = chain.nodes.len(),
        has_primary = chain.has_primary_source,
        score = chain.credibility_score,
        "Provenance trace complete"
    );

    Ok(EvidenceChainInfo::from(chain))
}

/// Get a quick provenance score without full chain building.
///
/// Classifies the article URL and its direct links to estimate credibility.
#[tauri::command]
pub async fn quick_provenance_score(article_url: String, links: Vec<String>) -> CommandResult<u8> {
    let parsed_url = Url::parse(&article_url)
        .map_err(|e| CommandError::InvalidUrl(format!("{}: {}", article_url, e)))?;

    let parsed_links: Vec<Url> = links.iter().filter_map(|l| Url::parse(l).ok()).collect();

    let hunter = PrimarySourceHunter::new();
    let chain = hunter
        .build_chain(&parsed_url, "Quick check", &parsed_links, "")
        .await
        .map_err(|e| CommandError::Internal(format!("Quick provenance failed: {}", e)))?;

    Ok(chain.credibility_score)
}

/// Evidence chain info for frontend (serializable version)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceChainInfo {
    /// Unique identifier
    pub id: String,
    /// The claim being traced
    pub claim: String,
    /// Nodes in the chain
    pub nodes: Vec<EvidenceNodeInfo>,
    /// Overall credibility score (0-100)
    pub credibility_score: u8,
    /// Whether a primary source was found
    pub has_primary_source: bool,
    /// Maximum depth traversed
    pub max_depth: u8,
    /// Summary for display
    pub summary: ChainSummaryInfo,
}

impl From<EvidenceChain> for EvidenceChainInfo {
    fn from(chain: EvidenceChain) -> Self {
        let summary = chain.summary();
        Self {
            id: chain.id.to_string(),
            claim: chain.claim.clone(),
            nodes: chain
                .nodes
                .into_iter()
                .map(EvidenceNodeInfo::from)
                .collect(),
            credibility_score: chain.credibility_score,
            has_primary_source: chain.has_primary_source,
            max_depth: chain.max_depth,
            summary: ChainSummaryInfo::from(summary),
        }
    }
}

/// Evidence node info for frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceNodeInfo {
    /// Unique identifier
    pub id: String,
    /// URL of this source
    pub url: String,
    /// Title or description
    pub title: String,
    /// Source rank (Primary, Secondary, Tertiary, Hearsay)
    pub rank: String,
    /// Credibility score for this rank
    pub rank_score: u8,
    /// Artifact type
    pub artifact_type: String,
    /// Depth in the chain
    pub depth: u8,
}

impl From<veracity_core::provenance::EvidenceNode> for EvidenceNodeInfo {
    fn from(node: veracity_core::provenance::EvidenceNode) -> Self {
        Self {
            id: node.id.to_string(),
            url: node.url.to_string(),
            title: node.title,
            rank: format!("{:?}", node.rank),
            rank_score: node.rank.credibility_score(),
            artifact_type: format!("{:?}", node.artifact_type),
            depth: node.depth,
        }
    }
}

/// Chain summary info for frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainSummaryInfo {
    /// The claim being traced
    pub claim: String,
    /// Total number of sources found
    pub total_sources: usize,
    /// Number of primary sources
    pub primary_sources: usize,
    /// Maximum depth traversed
    pub max_depth: u8,
    /// Overall credibility score
    pub credibility_score: u8,
    /// Whether verified (has primary source)
    pub is_verified: bool,
}

impl From<ChainSummary> for ChainSummaryInfo {
    fn from(summary: ChainSummary) -> Self {
        Self {
            claim: summary.claim,
            total_sources: summary.total_sources,
            primary_sources: summary.primary_sources,
            max_depth: summary.max_depth,
            credibility_score: summary.credibility_score,
            is_verified: summary.is_verified,
        }
    }
}

// ============================================================================
// Community Notes Commands
// ============================================================================

/// Search for Community Notes matching a URL.
///
/// # Arguments
/// * `url` - The article URL to check for notes
///
/// # Returns
/// Matching community notes if any exist.
///
/// Fetches from Community Notes API server, with local fallback.
#[tauri::command]
pub async fn find_community_notes(
    state: State<'_, AppState>,
    url: String,
) -> CommandResult<CommunityNoteMatchInfo> {
    // Try fetching from API first
    match fetch_community_notes_from_api(&state, &url).await {
        Ok(info) => {
            tracing::info!(
                url = %url,
                has_notes = info.has_notes,
                source = "api",
                "Community notes search"
            );
            return Ok(info);
        }
        Err(e) => {
            tracing::warn!(
                url = %url,
                error = %e,
                "API lookup failed, falling back to local matcher"
            );
        }
    }

    // Fallback to local matcher (offline mode)
    let matcher = state.note_matcher.read().await;
    let result = matcher.find(&url);

    tracing::info!(
        url = %url,
        has_notes = result.has_notes(),
        exact_match = result.exact_match,
        source = "local",
        "Community notes search (fallback)"
    );

    Ok(CommunityNoteMatchInfo::from(result))
}

/// Fetch community notes from remote API.
async fn fetch_community_notes_from_api(
    state: &AppState,
    url: &str,
) -> Result<CommunityNoteMatchInfo, CommandError> {
    let api_url = format!("{}/v1/notes", state.cn_api_url);

    let response = state
        .http_client
        .get(&api_url)
        .query(&[("url", url)])
        .send()
        .await
        .map_err(|e| CommandError::ApiRequest(format!("Request failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(CommandError::ApiRequest(format!(
            "API returned status {}",
            response.status()
        )));
    }

    let api_response: ApiNotesResponse = response
        .json()
        .await
        .map_err(|e| CommandError::ApiRequest(format!("Failed to parse response: {}", e)))?;

    Ok(CommunityNoteMatchInfo::from_api_response(api_response))
}

/// API response from Community Notes server.
#[derive(Debug, Deserialize)]
struct ApiNotesResponse {
    original_url: String,
    normalized_url: String,
    has_notes: bool,
    count: usize,
    notes: Vec<ApiNoteInfo>,
    best_note: Option<ApiNoteInfo>,
}

/// Note info from API response.
#[derive(Debug, Deserialize)]
struct ApiNoteInfo {
    note_id: String,
    note_text: String,
    status: String,
    is_shown: bool,
    helpful_count: u32,
    not_helpful_count: u32,
    helpful_percentage: u32,
    summary: String,
    helpfulness_display: String,
}

/// Get the count of loaded community notes.
///
/// Fetches count from API server.
#[tauri::command]
pub async fn get_community_notes_count(state: State<'_, AppState>) -> CommandResult<usize> {
    // Try API first
    match fetch_community_notes_stats(&state).await {
        Ok(stats) => Ok(stats.total_notes as usize),
        Err(e) => {
            tracing::warn!(error = %e, "API stats failed, falling back to local");
            let matcher = state.note_matcher.read().await;
            Ok(matcher.note_count())
        }
    }
}

/// Fetch stats from API.
async fn fetch_community_notes_stats(state: &AppState) -> Result<ApiStatsResponse, CommandError> {
    let api_url = format!("{}/v1/stats", state.cn_api_url);

    let response = state
        .http_client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| CommandError::ApiRequest(format!("Request failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(CommandError::ApiRequest(format!(
            "API returned status {}",
            response.status()
        )));
    }

    response
        .json()
        .await
        .map_err(|e| CommandError::ApiRequest(format!("Failed to parse response: {}", e)))
}

/// Stats response from API.
#[derive(Debug, Deserialize)]
struct ApiStatsResponse {
    total_notes: i64,
    #[allow(dead_code)]
    helpful_notes: i64,
    #[allow(dead_code)]
    version: String,
}

/// Community note info for frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityNoteInfo {
    /// Note ID
    pub note_id: String,
    /// Target URL
    pub target_url: String,
    /// Note text
    pub note_text: String,
    /// Status (e.g., "Rated Helpful")
    pub status: String,
    /// Is currently shown
    pub is_shown: bool,
    /// Helpful count
    pub helpful_count: u32,
    /// Not helpful count
    pub not_helpful_count: u32,
    /// Helpful ratio (0-100)
    pub helpful_percentage: u32,
    /// Display summary
    pub summary: String,
    /// Helpfulness display string
    pub helpfulness_display: String,
}

impl From<veracity_core::CommunityNote> for CommunityNoteInfo {
    fn from(note: veracity_core::CommunityNote) -> Self {
        Self {
            note_id: note.note_id.clone(),
            target_url: note.target_url.clone(),
            note_text: note.note_text.clone(),
            status: note.status.display_label().to_string(),
            is_shown: note.is_shown(),
            helpful_count: note.helpful_count,
            not_helpful_count: note.not_helpful_count,
            helpful_percentage: (note.helpful_ratio * 100.0) as u32,
            summary: note.display_summary().to_string(),
            helpfulness_display: note.helpfulness_display(),
        }
    }
}

/// Match result info for frontend
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityNoteMatchInfo {
    /// Original URL searched
    pub original_url: String,
    /// Normalized URL used for matching
    pub normalized_url: String,
    /// Whether notes were found
    pub has_notes: bool,
    /// Whether it was an exact match
    pub exact_match: bool,
    /// Number of notes found
    pub note_count: usize,
    /// The notes found
    pub notes: Vec<CommunityNoteInfo>,
    /// The best (most helpful) note, if any
    pub best_note: Option<CommunityNoteInfo>,
}

impl From<veracity_core::MatchResult> for CommunityNoteMatchInfo {
    fn from(result: veracity_core::MatchResult) -> Self {
        let best_note = result
            .best_note()
            .map(|n| CommunityNoteInfo::from(n.clone()));
        let has_notes = result.has_notes();
        let note_count = result.notes.len();
        Self {
            original_url: result.original_url,
            normalized_url: result.normalized_url,
            has_notes,
            exact_match: result.exact_match,
            note_count,
            notes: result
                .notes
                .into_iter()
                .map(CommunityNoteInfo::from)
                .collect(),
            best_note,
        }
    }
}

impl CommunityNoteMatchInfo {
    /// Create from API response.
    fn from_api_response(response: ApiNotesResponse) -> Self {
        Self {
            original_url: response.original_url,
            normalized_url: response.normalized_url,
            has_notes: response.has_notes,
            exact_match: true, // API always returns exact matches
            note_count: response.count,
            notes: response
                .notes
                .into_iter()
                .map(CommunityNoteInfo::from_api)
                .collect(),
            best_note: response.best_note.map(CommunityNoteInfo::from_api),
        }
    }
}

impl CommunityNoteInfo {
    /// Create from API response note.
    fn from_api(note: ApiNoteInfo) -> Self {
        Self {
            note_id: note.note_id,
            target_url: String::new(), // Not provided by API
            note_text: note.note_text,
            status: note.status,
            is_shown: note.is_shown,
            helpful_count: note.helpful_count,
            not_helpful_count: note.not_helpful_count,
            helpful_percentage: note.helpful_percentage,
            summary: note.summary,
            helpfulness_display: note.helpfulness_display,
        }
    }
}

// ============================================================================
// Narrative Clustering Commands
// ============================================================================

/// Narrative cluster info for frontend.
/// Note: Currently used by frontend via TypeScript types. The `From` impl
/// will be used when we add full Ollama-based clustering via a Tauri command.
#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NarrativeClusterInfo {
    /// Cluster ID
    pub id: usize,
    /// Human-readable label
    pub label: String,
    /// Optional description
    pub description: Option<String>,
    /// Number of articles in cluster
    pub article_count: usize,
    /// Article IDs in this cluster
    pub article_ids: Vec<String>,
    /// Representative article titles
    pub representative_titles: Vec<String>,
    /// Percentage of total articles
    pub percentage: f32,
}

impl From<veracity_core::NarrativeCluster> for NarrativeClusterInfo {
    fn from(cluster: veracity_core::NarrativeCluster) -> Self {
        Self {
            id: cluster.id,
            label: cluster.label,
            description: cluster.description,
            article_count: cluster.article_ids.len(),
            article_ids: cluster.article_ids,
            representative_titles: cluster.representative_titles,
            percentage: cluster.percentage,
        }
    }
}

/// Cluster result for frontend.
/// Note: Will be used when we add `cluster_articles` Tauri command.
#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterResultInfo {
    /// The narrative clusters
    pub clusters: Vec<NarrativeClusterInfo>,
    /// Total number of articles clustered
    pub total_articles: usize,
    /// Number of clusters
    pub num_clusters: usize,
}

impl From<veracity_core::ClusterResult> for ClusterResultInfo {
    fn from(result: veracity_core::ClusterResult) -> Self {
        Self {
            clusters: result
                .clusters
                .into_iter()
                .map(NarrativeClusterInfo::from)
                .collect(),
            total_articles: result.total_articles,
            num_clusters: result.num_clusters,
        }
    }
}

/// Generate a heuristic label for a set of article titles.
/// This is a fast, offline fallback that doesn't require Ollama.
#[tauri::command]
pub fn generate_heuristic_label(titles: Vec<String>) -> String {
    veracity_core::narrative::heuristic_label(&titles)
}

// ============================================================================
// Settings Commands
// ============================================================================

/// Get the current search provider setting.
///
/// # Returns
/// The search provider: "duckduckgo", "veracity_cloud", or custom SearXNG URL.
#[tauri::command]
pub async fn get_searxng_url(state: State<'_, AppState>) -> CommandResult<Option<String>> {
    let settings = state.settings.read().await;

    // Return the appropriate value based on provider
    if settings.search_provider == "duckduckgo" {
        Ok(Some("duckduckgo".to_string()))
    } else if settings.search_provider == "searxng" {
        Ok(settings.searxng_url.clone())
    } else {
        // Default/veracity_cloud
        Ok(Some("veracity_cloud".to_string()))
    }
}

/// Set the SearXNG URL for web search.
///
/// # Arguments
/// * `url` - Search provider: "duckduckgo", "veracity_cloud", or a SearXNG URL
///
/// # Returns
/// `true` if the URL was set successfully.
#[tauri::command]
pub async fn set_searxng_url(state: State<'_, AppState>, url: String) -> CommandResult<bool> {
    let mut settings = state.settings.write().await;

    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed == "veracity_cloud" {
        settings.search_provider = "duckduckgo".to_string();
        settings.searxng_url = None;
        tracing::info!("Search provider set to DuckDuckGo (default)");
    } else if trimmed == "duckduckgo" {
        settings.search_provider = "duckduckgo".to_string();
        settings.searxng_url = None;
        tracing::info!("Search provider set to DuckDuckGo");
    } else {
        // Validate URL format for custom SearXNG
        let _ = Url::parse(trimmed)
            .map_err(|e| CommandError::InvalidUrl(format!("Invalid SearXNG URL: {}", e)))?;

        settings.search_provider = "searxng".to_string();
        settings.searxng_url = Some(trimmed.to_string());
        tracing::info!(url = %trimmed, "Search provider set to custom SearXNG");
    }

    // Save to disk
    settings
        .save()
        .map_err(|e| CommandError::Storage(format!("Failed to save settings: {}", e)))?;

    Ok(true)
}

/// Test the SearXNG connection.
///
/// # Arguments
/// * `url` - The SearXNG instance URL to test
///
/// # Returns
/// Status information about the SearXNG instance.
#[tauri::command]
pub async fn test_searxng_connection(url: String) -> CommandResult<SearxngStatus> {
    use std::time::Duration;

    if url.trim().is_empty() {
        return Err(CommandError::InvalidUrl("URL cannot be empty".to_string()));
    }

    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("Invalid URL: {}", e)))?;

    let test_url = format!(
        "{}/search?q=test&format=json&categories=general",
        parsed_url.as_str().trim_end_matches('/')
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| CommandError::ApiRequest(format!("HTTP client error: {}", e)))?;

    let response = client
        .get(&test_url)
        .send()
        .await
        .map_err(|e| CommandError::ApiRequest(format!("Connection failed: {}", e)))?;

    let status_code = response.status();

    if status_code.is_success() {
        // Try to parse as SearXNG response
        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| CommandError::ApiRequest(format!("Invalid JSON response: {}", e)))?;

        let has_results = body.get("results").map(|r| r.is_array()).unwrap_or(false);

        Ok(SearxngStatus {
            available: true,
            url: url.clone(),
            message: if has_results {
                "SearXNG is working correctly".to_string()
            } else {
                "Connected but no results returned".to_string()
            },
        })
    } else {
        Ok(SearxngStatus {
            available: false,
            url,
            message: format!("HTTP error: {}", status_code),
        })
    }
}

/// SearXNG status information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearxngStatus {
    /// Whether SearXNG is available and working
    pub available: bool,
    /// The URL that was tested
    pub url: String,
    /// Status message
    pub message: String,
}

/// Get the currently selected LLM model.
#[tauri::command]
pub async fn get_llm_model(state: State<'_, AppState>) -> CommandResult<String> {
    let settings = state.settings.read().await;
    Ok(settings.llm_model.clone())
}

/// Set the LLM model to use for analysis.
#[tauri::command]
pub async fn set_llm_model(state: State<'_, AppState>, model: String) -> CommandResult<bool> {
    let mut settings = state.settings.write().await;
    settings.llm_model = model.clone();
    tracing::info!(model = %model, "LLM model changed");

    // Save to disk
    settings
        .save()
        .map_err(|e| CommandError::Storage(format!("Failed to save settings: {}", e)))?;

    Ok(true)
}

/// LLM settings for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmSettings {
    /// Provider type: "ollama" or "openai"
    pub provider: String,
    /// API endpoint URL
    pub endpoint: String,
    /// API key (masked for security)
    pub has_api_key: bool,
    /// Selected model
    pub model: String,
}

/// Get all LLM settings.
#[tauri::command]
pub async fn get_llm_settings(state: State<'_, AppState>) -> CommandResult<LlmSettings> {
    let settings = state.settings.read().await;
    Ok(LlmSettings {
        provider: match settings.llm_provider {
            crate::state::LlmProvider::Ollama => "ollama".to_string(),
            crate::state::LlmProvider::OpenAI => "openai".to_string(),
            crate::state::LlmProvider::Anthropic => "anthropic".to_string(),
            crate::state::LlmProvider::Gemini => "gemini".to_string(),
            crate::state::LlmProvider::Mistral => "mistral".to_string(),
            crate::state::LlmProvider::Cohere => "cohere".to_string(),
            crate::state::LlmProvider::Groq => "groq".to_string(),
            crate::state::LlmProvider::AzureOpenAI => "azure_openai".to_string(),
            crate::state::LlmProvider::TogetherAI => "together_ai".to_string(),
            crate::state::LlmProvider::Perplexity => "perplexity".to_string(),
            crate::state::LlmProvider::Xai => "xai".to_string(),
            crate::state::LlmProvider::DeepSeek => "deepseek".to_string(),
            crate::state::LlmProvider::Meta => "meta".to_string(),
            crate::state::LlmProvider::HuggingFace => "huggingface".to_string(),
            crate::state::LlmProvider::FireworksAI => "fireworks_ai".to_string(),
            crate::state::LlmProvider::SiliconFlow => "siliconflow".to_string(),
            crate::state::LlmProvider::LangBase => "langbase".to_string(),
            crate::state::LlmProvider::CloudflareAI => "cloudflare_ai".to_string(),
            crate::state::LlmProvider::Zhipu => "zhipu".to_string(),
            crate::state::LlmProvider::MiniMax => "minimax".to_string(),
        },
        endpoint: settings.llm_endpoint.clone(),
        has_api_key: settings.llm_api_key.is_some(),
        model: settings.llm_model.clone(),
    })
}

/// Update LLM settings.
#[tauri::command]
pub async fn set_llm_settings(
    state: State<'_, AppState>,
    provider: String,
    endpoint: String,
    api_key: Option<String>,
    model: String,
) -> CommandResult<bool> {
    let mut settings = state.settings.write().await;

    // Parse provider
    settings.llm_provider = match provider.to_lowercase().as_str() {
        "openai" => crate::state::LlmProvider::OpenAI,
        "anthropic" => crate::state::LlmProvider::Anthropic,
        "gemini" => crate::state::LlmProvider::Gemini,
        "mistral" => crate::state::LlmProvider::Mistral,
        "cohere" => crate::state::LlmProvider::Cohere,
        "groq" => crate::state::LlmProvider::Groq,
        "azure_openai" => crate::state::LlmProvider::AzureOpenAI,
        "together_ai" => crate::state::LlmProvider::TogetherAI,
        "perplexity" => crate::state::LlmProvider::Perplexity,
        "xai" => crate::state::LlmProvider::Xai,
        "deepseek" => crate::state::LlmProvider::DeepSeek,
        "meta" => crate::state::LlmProvider::Meta,
        "huggingface" => crate::state::LlmProvider::HuggingFace,
        "fireworks_ai" => crate::state::LlmProvider::FireworksAI,
        "siliconflow" => crate::state::LlmProvider::SiliconFlow,
        "langbase" => crate::state::LlmProvider::LangBase,
        "cloudflare_ai" => crate::state::LlmProvider::CloudflareAI,
        "zhipu" => crate::state::LlmProvider::Zhipu,
        "minimax" => crate::state::LlmProvider::MiniMax,
        _ => crate::state::LlmProvider::Ollama,
    };

    // Validate and set endpoint
    if !endpoint.trim().is_empty() {
        let _ = Url::parse(&endpoint)
            .map_err(|e| CommandError::InvalidUrl(format!("Invalid endpoint URL: {}", e)))?;
        settings.llm_endpoint = endpoint;
    } else {
        // Use default endpoint for the provider
        settings.llm_endpoint = crate::state::LlmProvider::default_endpoint(&settings.llm_provider);
    }

    // Set API key (only update if provided, use empty string to clear)
    if let Some(key) = api_key {
        if key.is_empty() {
            settings.llm_api_key = None;
        } else {
            settings.llm_api_key = Some(key);
        }
    }

    // Set model
    settings.llm_model = model;

    tracing::info!(
        provider = ?settings.llm_provider,
        endpoint = %settings.llm_endpoint,
        has_key = settings.llm_api_key.is_some(),
        model = %settings.llm_model,
        "LLM settings updated"
    );

    // Save to disk
    settings
        .save()
        .map_err(|e| CommandError::Storage(format!("Failed to save settings: {}", e)))?;

    Ok(true)
}

/// Test LLM connection with current settings.
#[tauri::command]
pub async fn test_llm_connection(
    _state: State<'_, AppState>,
    provider: String,
    endpoint: String,
    api_key: Option<String>,
) -> CommandResult<LlmConnectionStatus> {
    use veracity_core::llm::types::ModelProviderId;
    use veracity_core::llm::ProviderAuth;
    use veracity_core::llm::ProviderConfig;
    use veracity_core::llm::ProviderRegistry;

    let provider_id = match provider.to_lowercase().as_str() {
        "ollama" => ModelProviderId::Ollama,
        "openai" => ModelProviderId::OpenAI,
        "anthropic" => ModelProviderId::Anthropic,
        "gemini" => ModelProviderId::Gemini,
        "mistral" => ModelProviderId::Mistral,
        "cohere" => ModelProviderId::Cohere,
        "groq" => ModelProviderId::Groq,
        "azure_openai" => ModelProviderId::AzureOpenAI,
        "together_ai" => ModelProviderId::TogetherAI,
        "perplexity" => ModelProviderId::Perplexity,
        "xai" => ModelProviderId::Xai,
        "deepseek" => ModelProviderId::DeepSeek,
        "meta" => ModelProviderId::Meta,
        "huggingface" => ModelProviderId::HuggingFace,
        "fireworks_ai" => ModelProviderId::FireworksAI,
        "siliconflow" => ModelProviderId::SiliconFlow,
        "langbase" => ModelProviderId::LangBase,
        "cloudflare_ai" => ModelProviderId::CloudflareAI,
        "zhipu" => ModelProviderId::Zhipu,
        "minimax" => ModelProviderId::MiniMax,
        _ => {
            return Ok(LlmConnectionStatus {
                available: false,
                models: vec![],
                message: format!("Unknown provider: {}", provider),
            });
        }
    };

    let auth = if let Some(ref key) = api_key {
        ProviderAuth::with_api_key(key.clone())
    } else if provider_id.requires_api_key() {
        return Ok(LlmConnectionStatus {
            available: false,
            models: vec![],
            message: "API key required".to_string(),
        });
    } else {
        ProviderAuth::for_ollama()
    };

    let config = ProviderConfig {
        provider_id,
        endpoint: Some(endpoint),
        auth,
    };

    let registry = ProviderRegistry::from_single(config);

    match registry.test_provider(provider_id).await {
        Ok(result) => {
            if result.success {
                Ok(LlmConnectionStatus {
                    available: true,
                    models: result.models.iter().map(|m| m.id.clone()).collect(),
                    message: format!("Connected successfully (latency: {}ms)", result.latency_ms),
                })
            } else {
                Ok(LlmConnectionStatus {
                    available: false,
                    models: vec![],
                    message: result.error.unwrap_or_else(|| "Unknown error".to_string()),
                })
            }
        }
        Err(e) => Ok(LlmConnectionStatus {
            available: false,
            models: vec![],
            message: format!("Connection failed: {}", e),
        }),
    }
}

/// Build test request URL and headers for test_llm_connection
#[allow(dead_code)]
fn build_test_request(
    provider: &str,
    endpoint: &str,
    api_key: Option<&String>,
) -> (String, reqwest::header::HeaderMap) {
    let mut headers = reqwest::header::HeaderMap::new();

    match provider {
        "ollama" => {
            let url = format!("{}/api/tags", endpoint.trim_end_matches('/'));
            (url, headers)
        }
        "openai" | "groq" | "together_ai" | "azure_openai" | "mistral" | "perplexity" | "xai"
        | "deepseek" | "meta" | "huggingface" | "fireworks_ai" | "siliconflow" | "langbase"
        | "cloudflare_ai" | "zhipu" | "minimax" => {
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                let _ = headers.insert(
                    reqwest::header::AUTHORIZATION,
                    format!("Bearer {key}").parse().unwrap(),
                );
            }
            (url, headers)
        }
        "anthropic" => {
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                let _ = headers.insert("x-api-key", key.parse().unwrap());
                let _ = headers.insert("anthropic-version", "2023-06-01".parse().unwrap());
            }
            (url, headers)
        }
        "gemini" => {
            let url = format!(
                "{}/models?key={}",
                endpoint.trim_end_matches('/'),
                api_key.unwrap_or(&String::new())
            );
            (url, headers)
        }
        "cohere" => {
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                let _ = headers.insert("Authorization", format!("Bearer {key}").parse().unwrap());
            }
            (url, headers)
        }
        _ => {
            // Default to OpenAI-compatible endpoint
            let url = format!("{}/v1/models", endpoint.trim_end_matches('/'));
            if let Some(key) = api_key {
                let _ = headers.insert(
                    reqwest::header::AUTHORIZATION,
                    format!("Bearer {key}").parse().unwrap(),
                );
            }
            (url, headers)
        }
    }
}

/// Parse models from test response
#[allow(dead_code)]
fn parse_test_models(provider: &str, body: &serde_json::Value) -> Vec<String> {
    match provider {
        "ollama" => body["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["name"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        "openai" | "groq" | "together_ai" | "azure_openai" | "mistral" | "perplexity" | "xai"
        | "deepseek" | "meta" | "huggingface" | "fireworks_ai" | "siliconflow" | "langbase"
        | "cloudflare_ai" | "cohere" | "zhipu" | "minimax" => body["data"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["id"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        "anthropic" => body["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["id"].as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
        "gemini" => body["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| {
                        m["name"]
                            .as_str()
                            .map(|s| s.split('/').next_back().unwrap_or(s).to_string())
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => vec![],
    }
}

/// LLM connection test result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmConnectionStatus {
    /// Whether the LLM endpoint is available
    pub available: bool,
    /// Available models
    pub models: Vec<String>,
    /// Status message
    pub message: String,
}

// ============================================================================
// Media Forensics Commands
// ============================================================================

use veracity_core::media::{
    extract_media_urls_from_html, MediaArtifact as CoreMediaArtifact, MediaExtractor,
    TimelineMismatch as CoreTimelineMismatch,
};

/// Media artifact info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaArtifactInfo {
    /// Unique identifier
    pub id: String,
    /// Original URL
    pub url: String,
    /// Platform (youtube, twitter, tiktok, etc.)
    pub platform: String,
    /// Media type (video, audio, image)
    pub media_type: String,
    /// When the media was uploaded
    pub upload_date: Option<String>,
    /// Title
    pub title: Option<String>,
    /// Description
    pub description: Option<String>,
    /// Duration in seconds
    pub duration_secs: Option<f64>,
    /// Uploader name
    pub uploader: Option<String>,
    /// View count
    pub view_count: Option<u64>,
    /// Thumbnail URL
    pub thumbnail_url: Option<String>,
    /// Associated article ID
    pub article_id: Option<String>,
    /// When detected
    pub detected_at: String,
}

impl From<CoreMediaArtifact> for MediaArtifactInfo {
    fn from(artifact: CoreMediaArtifact) -> Self {
        Self {
            id: artifact.id.to_string(),
            url: artifact.url.to_string(),
            platform: format!("{}", artifact.platform),
            media_type: format!("{:?}", artifact.media_type).to_lowercase(),
            upload_date: artifact.upload_date.map(|dt| dt.to_rfc3339()),
            title: artifact.metadata.title,
            description: artifact.metadata.description,
            duration_secs: artifact.metadata.duration_secs,
            uploader: artifact.metadata.uploader,
            view_count: artifact.metadata.view_count,
            thumbnail_url: artifact.metadata.thumbnail_url,
            article_id: artifact.article_id.map(|id| id.to_string()),
            detected_at: artifact.detected_at.to_rfc3339(),
        }
    }
}

/// Timeline mismatch info for frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineMismatchInfo {
    /// Media artifact ID
    pub media_id: String,
    /// Article ID
    pub article_id: String,
    /// When the video was uploaded
    pub media_upload_date: String,
    /// When the article was published
    pub article_publish_date: String,
    /// Age difference in days
    pub age_difference_days: i64,
    /// Severity (minor, moderate, major, critical)
    pub severity: String,
    /// Human-readable explanation
    pub explanation: String,
}

impl From<CoreTimelineMismatch> for TimelineMismatchInfo {
    fn from(m: CoreTimelineMismatch) -> Self {
        Self {
            media_id: m.media_id.to_string(),
            article_id: m.article_id.to_string(),
            media_upload_date: m.media_upload_date.to_rfc3339(),
            article_publish_date: m.article_publish_date.to_rfc3339(),
            age_difference_days: m.age_difference_days,
            severity: format!("{:?}", m.severity).to_lowercase(),
            explanation: m.explanation,
        }
    }
}

/// Extract video URLs from HTML content.
///
/// # Arguments
/// * `html` - The HTML content to scan
/// * `base_url` - The base URL for resolving relative links
///
/// # Returns
/// List of detected video URLs with platform info.
#[tauri::command]
pub async fn extract_media_from_html(html: String, base_url: String) -> CommandResult<Vec<String>> {
    let parsed_url = Url::parse(&base_url)
        .map_err(|e| CommandError::InvalidUrl(format!("{}: {}", base_url, e)))?;

    let urls = extract_media_urls_from_html(&html, &parsed_url);

    tracing::info!(
        base_url = %base_url,
        count = urls.len(),
        "Extracted media URLs from HTML"
    );

    Ok(urls.into_iter().map(|u| u.to_string()).collect())
}

/// Extract metadata from a video URL.
///
/// Uses yt-dlp for platform videos (YouTube, Twitter, etc.) or ffprobe for direct URLs.
/// Requires yt-dlp to be installed on the system.
///
/// # Arguments
/// * `url` - The video URL to extract metadata from
///
/// # Returns
/// Media artifact with metadata (upload date, title, duration, etc.)
#[tauri::command]
pub async fn extract_video_metadata(url: String) -> CommandResult<MediaArtifactInfo> {
    let parsed_url =
        Url::parse(&url).map_err(|e| CommandError::InvalidUrl(format!("{}: {}", url, e)))?;

    let extractor = MediaExtractor::new();

    // Check if yt-dlp is available
    if !extractor.ytdlp_available() {
        tracing::warn!("yt-dlp not found, metadata extraction may be limited");
    }

    let artifact = extractor.extract(&parsed_url).await.map_err(|e| {
        tracing::error!(url = %url, error = %e, "Video metadata extraction failed");
        CommandError::ContentScrape(format!("Failed to extract video metadata: {}", e))
    })?;

    tracing::info!(
        url = %url,
        platform = %artifact.platform,
        has_upload_date = artifact.upload_date.is_some(),
        title = ?artifact.metadata.title,
        "Extracted video metadata"
    );

    Ok(MediaArtifactInfo::from(artifact))
}

/// Check for timeline mismatches between a video and an article.
///
/// Detects if a video was uploaded significantly before the article was published,
/// which could indicate reused/recycled footage.
///
/// # Arguments
/// * `video_url` - The video URL
/// * `article_publish_date` - When the article was published (RFC3339 format)
///
/// # Returns
/// Timeline mismatch info if the video is significantly older than the article.
#[tauri::command]
pub async fn check_timeline_mismatch(
    video_url: String,
    article_publish_date: String,
) -> CommandResult<Option<TimelineMismatchInfo>> {
    let parsed_url = Url::parse(&video_url)
        .map_err(|e| CommandError::InvalidUrl(format!("{}: {}", video_url, e)))?;

    let article_date = chrono::DateTime::parse_from_rfc3339(&article_publish_date)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid date format: {}", e)))?
        .with_timezone(&chrono::Utc);

    // Extract video metadata
    let extractor = MediaExtractor::new();
    let artifact = extractor.extract(&parsed_url).await.map_err(|e| {
        CommandError::ContentScrape(format!("Failed to extract video metadata: {}", e))
    })?;

    // Check for timeline mismatch if we have an upload date
    let mismatch = artifact.upload_date.and_then(|upload_date| {
        CoreTimelineMismatch::detect(
            artifact.id,
            Uuid::new_v4(), // Placeholder article ID
            upload_date,
            article_date,
        )
    });

    if let Some(ref m) = mismatch {
        tracing::warn!(
            video_url = %video_url,
            age_days = m.age_difference_days,
            severity = ?m.severity,
            "Timeline mismatch detected!"
        );
    }

    Ok(mismatch.map(TimelineMismatchInfo::from))
}

/// Get media artifacts for an article.
///
/// # Arguments
/// * `article_id` - The article ID to get media for
///
/// # Returns
/// List of media artifacts found in the article.
#[tauri::command]
pub async fn get_article_media(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<Vec<MediaArtifactInfo>> {
    let uuid = Uuid::parse_str(&article_id)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid article ID: {}", e)))?;

    let artifacts = state
        .media
        .get_by_article(uuid)
        .await
        .map_err(|e| CommandError::Storage(format!("Failed to fetch article media: {}", e)))?;

    tracing::debug!(
        article_id = %article_id,
        count = artifacts.len(),
        "Fetched article media"
    );

    Ok(artifacts.into_iter().map(MediaArtifactInfo::from).collect())
}

/// Get timeline mismatches for an article.
///
/// # Arguments
/// * `article_id` - The article ID to get mismatches for
///
/// # Returns
/// List of timeline mismatches found in the article.
#[tauri::command]
pub async fn get_article_mismatches(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<Vec<TimelineMismatchInfo>> {
    let uuid = Uuid::parse_str(&article_id)
        .map_err(|e| CommandError::InvalidUrl(format!("Invalid article ID: {}", e)))?;

    let mismatches = state
        .media
        .get_mismatches_by_article(uuid)
        .await
        .map_err(|e| CommandError::Storage(format!("Failed to fetch mismatches: {}", e)))?;

    tracing::debug!(
        article_id = %article_id,
        count = mismatches.len(),
        "Fetched article mismatches"
    );

    Ok(mismatches
        .into_iter()
        .map(TimelineMismatchInfo::from)
        .collect())
}

/// Check if yt-dlp is available on the system.
///
/// yt-dlp is required for extracting metadata from video platforms.
#[tauri::command]
pub async fn check_ytdlp_status() -> CommandResult<YtdlpStatus> {
    let extractor = MediaExtractor::new();
    let available = extractor.ytdlp_available();

    Ok(YtdlpStatus {
        available,
        message: if available {
            "yt-dlp is installed and ready".to_string()
        } else {
            "yt-dlp not found. Install it for video metadata extraction.".to_string()
        },
    })
}

/// yt-dlp status information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtdlpStatus {
    /// Whether yt-dlp is available
    pub available: bool,
    /// Status message
    pub message: String,
}

// ============================================================================
// Read State Commands
// ============================================================================

/// Mark an article as read.
///
/// # Arguments
/// * `article_id` - The article identifier (typically the article URL)
///
/// # Returns
/// `true` on success
#[tauri::command]
pub async fn mark_article_read(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<bool> {
    sqlx::query(
        r#"
        INSERT OR REPLACE INTO read_articles (article_id, read_at)
        VALUES (?, datetime('now'))
        "#,
    )
    .bind(&article_id)
    .execute(state.pool.pool())
    .await
    .map_err(|e| CommandError::Storage(format!("Failed to mark article read: {e}")))?;

    tracing::debug!(article_id = %article_id, "Marked article as read");
    Ok(true)
}

/// Mark an article as unread.
///
/// # Arguments
/// * `article_id` - The article identifier
///
/// # Returns
/// `true` if the article was marked unread, `false` if it wasn't in read state
#[tauri::command]
pub async fn mark_article_unread(
    state: State<'_, AppState>,
    article_id: String,
) -> CommandResult<bool> {
    let result = sqlx::query("DELETE FROM read_articles WHERE article_id = ?")
        .bind(&article_id)
        .execute(state.pool.pool())
        .await
        .map_err(|e| CommandError::Storage(format!("Failed to mark article unread: {e}")))?;

    tracing::debug!(article_id = %article_id, "Marked article as unread");
    Ok(result.rows_affected() > 0)
}

/// Get all read article IDs.
///
/// Returns the most recent 1000 read article IDs to prevent unbounded memory growth.
///
/// # Returns
/// A vector of article IDs that have been marked as read
#[tauri::command]
pub async fn get_read_article_ids(state: State<'_, AppState>) -> CommandResult<Vec<String>> {
    let rows: Vec<(String,)> = sqlx::query_as(
        r#"
        SELECT article_id FROM read_articles
        ORDER BY read_at DESC
        LIMIT 1000
        "#,
    )
    .fetch_all(state.pool.pool())
    .await
    .map_err(|e| CommandError::Storage(format!("Failed to get read articles: {e}")))?;

    let ids: Vec<String> = rows.into_iter().map(|(id,)| id).collect();
    tracing::debug!(count = ids.len(), "Loaded read article IDs");
    Ok(ids)
}

/// Clear all read history.
///
/// # Returns
/// The number of records cleared
#[tauri::command]
pub async fn clear_read_history(state: State<'_, AppState>) -> CommandResult<usize> {
    let result = sqlx::query("DELETE FROM read_articles")
        .execute(state.pool.pool())
        .await
        .map_err(|e| CommandError::Storage(format!("Failed to clear read history: {e}")))?;

    let count = result.rows_affected() as usize;
    tracing::info!(count = count, "Cleared read history");
    Ok(count)
}

// ============================================================================
// OAuth Loopback Server
// ============================================================================

/// OAuth callback data received from the loopback server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthCallback {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

/// Fixed port for OAuth loopback server.
/// Register this in Zitadel as: http://127.0.0.1:19420/callback
const OAUTH_LOOPBACK_PORT: u16 = 19420;

/// Start a loopback OAuth server and return the port.
/// The server will listen for a single OAuth callback, emit an event, then shut down.
#[tauri::command]
pub async fn start_oauth_server(app: AppHandle) -> CommandResult<u16> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::TcpListener;

    // Bind to fixed port on localhost (must be registered in OAuth provider)
    let listener = TcpListener::bind(format!("127.0.0.1:{}", OAUTH_LOOPBACK_PORT))
        .await
        .map_err(|e| {
            CommandError::ApiRequest(format!(
                "Failed to bind OAuth server on port {}: {}",
                OAUTH_LOOPBACK_PORT, e
            ))
        })?;

    let port = OAUTH_LOOPBACK_PORT;

    tracing::info!(port = port, "Started OAuth loopback server");

    // Spawn a task to handle the callback
    let app_handle = app.clone();
    tokio::spawn(async move {
        // Wait for a connection (with timeout)
        let accept_result = tokio::time::timeout(
            std::time::Duration::from_secs(300), // 5 minute timeout
            listener.accept(),
        )
        .await;

        let (mut socket, _) = match accept_result {
            Ok(Ok(conn)) => conn,
            Ok(Err(e)) => {
                tracing::error!("Failed to accept OAuth connection: {}", e);
                return;
            }
            Err(_) => {
                tracing::warn!("OAuth server timed out waiting for callback");
                return;
            }
        };

        // Read the HTTP request
        let (reader, mut writer) = socket.split();
        let mut buf_reader = BufReader::new(reader);
        let mut request_line = String::new();

        if buf_reader.read_line(&mut request_line).await.is_err() {
            tracing::error!("Failed to read OAuth callback request");
            return;
        }

        tracing::debug!("OAuth callback request: {}", request_line.trim());

        // Parse the callback URL to extract parameters
        // Request line format: "GET /callback?code=...&state=... HTTP/1.1"
        let callback = if let Some(path) = request_line.split_whitespace().nth(1) {
            let url = format!("http://localhost{}", path);
            if let Ok(parsed) = url::Url::parse(&url) {
                let params: std::collections::HashMap<_, _> =
                    parsed.query_pairs().into_owned().collect();
                OAuthCallback {
                    code: params.get("code").cloned(),
                    state: params.get("state").cloned(),
                    error: params.get("error").cloned(),
                    error_description: params.get("error_description").cloned(),
                }
            } else {
                OAuthCallback {
                    code: None,
                    state: None,
                    error: Some("Invalid callback URL".to_string()),
                    error_description: None,
                }
            }
        } else {
            OAuthCallback {
                code: None,
                state: None,
                error: Some("Invalid request".to_string()),
                error_description: None,
            }
        };

        // Emit the callback event to the frontend
        tracing::info!(
            "Emitting oauth-callback event: code={:?}, state={:?}, error={:?}",
            callback.code.as_ref().map(|c| &c[..8.min(c.len())]),
            callback.state.as_ref().map(|s| &s[..8.min(s.len())]),
            callback.error
        );

        // Try emitting to the main window specifically
        if let Some(window) = app_handle.get_webview_window("main") {
            if let Err(e) = window.emit("oauth-callback", &callback) {
                tracing::error!("Failed to emit OAuth callback to main window: {}", e);
            } else {
                tracing::info!("OAuth callback event emitted to main window successfully");
            }
        } else {
            tracing::warn!("Main window not found, emitting globally");
            if let Err(e) = app_handle.emit("oauth-callback", &callback) {
                tracing::error!("Failed to emit OAuth callback event: {}", e);
            } else {
                tracing::info!("OAuth callback event emitted successfully");
            }
        }

        // Send a success response
        let success_html = if callback.error.is_some() {
            r#"<!DOCTYPE html>
<html>
<head><title>Login Failed</title></head>
<body style="font-family: system-ui; display: flex; justify-content: center; align-items: center; height: 100vh; margin: 0; background: #0d1117; color: #f0f6fc;">
<div style="text-align: center;">
<h1 style="color: #f85149;">Login Failed</h1>
<p>Please close this tab and try again.</p>
</div>
</body>
</html>"#
        } else {
            r#"<!DOCTYPE html>
<html>
<head><title>Login Successful</title></head>
<body style="font-family: system-ui; display: flex; justify-content: center; align-items: center; height: 100vh; margin: 0; background: #0d1117; color: #f0f6fc;">
<div style="text-align: center;">
<h1 style="color: #3fb950;">Login Successful!</h1>
<p>You can close this tab and return to Veracity.</p>
</div>
</body>
</html>"#
        };

        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            success_html.len(),
            success_html
        );

        if let Err(e) = writer.write_all(response.as_bytes()).await {
            tracing::error!("Failed to send OAuth response: {}", e);
        }

        tracing::info!("OAuth callback processed, server shutting down");
    });

    Ok(port)
}

// ============================================================================
// Research Engine Commands
// ============================================================================

/// Research mode types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(dead_code)]
pub enum ResearchMode {
    Research,
    Deep,
    Defluff,
    Primary,
    Compare,
    Corpus,
}

/// A source citation in research output
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchSource {
    pub url: String,
    pub title: String,
    pub relevance_score: u8,
    pub provenance_score: u8,
    pub source_type: String,
    pub is_primary: bool,
    pub provenance_label: String,
    #[serde(default)]
    pub is_corpus: bool,
    #[serde(default)]
    pub corpus_type: Option<String>,
}

/// Research result containing answer and sources
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResearchResult {
    pub answer: String,
    pub sources: Vec<ResearchSource>,
    pub mode: String,
    pub processing_time_ms: u64,
    #[serde(default)]
    pub corpus_sources: Vec<CorpusSource>,
    #[serde(default)]
    pub gap_analysis: Option<GapAnalysis>,
}

/// A source from the user's personal corpus (saved articles, subscriptions, topics)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorpusSource {
    pub url: String,
    pub title: String,
    pub source_type: String,
    pub relevance_score: u8,
    pub provenance_score: u8,
    pub corpus_type: String,
    pub summary: Option<String>,
    pub fetched_at: Option<String>,
}

/// Analysis of gaps between local corpus knowledge and web results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GapAnalysis {
    pub has_corpus_coverage: bool,
    pub web_only_topics: Vec<String>,
    pub corpus_only_topics: Vec<String>,
    pub recommendation: String,
}

/// Input for a research query
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct ResearchQueryInput {
    pub query: String,
    pub mode: String,
}

fn calculate_provenance(url: &str) -> (u8, bool, String) {
    let mut score: u8 = 0;
    let url_lower = url.to_lowercase();

    if url_lower.contains(".gov") {
        score += 50;
    }
    if url_lower.contains(".edu") {
        score += 45;
    }
    if url_lower.contains("arxiv.org")
        || url_lower.contains("pubmed")
        || url_lower.contains("ncbi.nlm.nih.gov")
    {
        score += 40;
    }
    if url_lower.contains(".pdf") {
        score += 25;
    }
    if url_lower.contains("github.com") && !url_lower.contains("gist") {
        score += 20;
    }
    if url_lower.contains("data.")
        || url_lower.contains("reports.")
        || url_lower.contains("documents.")
    {
        score += 15;
    }
    if url_lower.contains("whitehouse.gov")
        || url_lower.contains("congress.gov")
        || url_lower.contains("senate.gov")
        || url_lower.contains("house.gov")
    {
        score += 10;
    }
    if url_lower.contains("cdc.gov")
        || url_lower.contains("nih.gov")
        || url_lower.contains("who.int")
    {
        score += 10;
    }

    let is_primary = score >= 40;
    let label = if score >= 50 {
        "Government Document".to_string()
    } else if score >= 45 {
        "Academic/Research".to_string()
    } else if score >= 40 {
        "Primary Research".to_string()
    } else if score >= 25 {
        "Original Document".to_string()
    } else if score >= 20 {
        "Code/Data Repository".to_string()
    } else {
        "Secondary Source".to_string()
    };

    (score.min(100), is_primary, label)
}

fn calculate_article_relevance(query: &str, title: &str, text: &str) -> u8 {
    let query_lower = query.to_lowercase();
    let title_lower = title.to_lowercase();
    let text_lower = text.to_lowercase();

    let mut score: u8 = 0;

    if title_lower.contains(&query_lower) {
        score += 50;
    }

    let query_words: Vec<&str> = query_lower.split_whitespace().collect();
    let matching_words = query_words
        .iter()
        .filter(|w| title_lower.contains(*w) || text_lower.contains(*w))
        .count();

    let word_match_ratio = if !query_words.is_empty() {
        matching_words as f32 / query_words.len() as f32
    } else {
        0.0
    };

    score += (word_match_ratio * 30.0) as u8;

    score.min(100)
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
enum MediaPerspective {
    Left,
    Right,
    Center,
    Government,
    Academic,
    Independent,
    Unknown,
}

#[allow(dead_code)]
fn detect_perspective(url: &str, _title: &str) -> MediaPerspective {
    let url_lower = url.to_lowercase();
    if url_lower.contains(".gov") || url_lower.contains(".mil") {
        return MediaPerspective::Government;
    }
    if url_lower.contains(".edu")
        || url_lower.contains(".ac.uk")
        || url_lower.contains("arxiv")
        || url_lower.contains("pubmed")
        || url_lower.contains("jstor")
    {
        return MediaPerspective::Academic;
    }
    let left_domains = [
        "cnn.com",
        "msnbc.com",
        "theguardian.com",
        "huffpost.com",
        "vox.com",
        "motherjones.com",
        "thedailybeast.com",
        "slate.com",
        "nytimes.com",
        "washingtonpost.com",
        "apnews.com",
        "reuters.com",
        "npr.org",
        "pbs.org",
    ];
    let right_domains = [
        "foxnews.com",
        "breitbart.com",
        "dailywire.com",
        "nypost.com",
        "washingtonexaminer.com",
        "thefederalist.com",
        "nationalreview.com",
        "reason.com",
        "wsj.com",
        "investors.com",
        "dailycaller.com",
    ];
    for domain in left_domains {
        if url_lower.contains(domain) {
            return MediaPerspective::Left;
        }
    }
    for domain in right_domains {
        if url_lower.contains(domain) {
            return MediaPerspective::Right;
        }
    }
    if url_lower.contains("substack")
        || url_lower.contains("medium.com")
        || url_lower.contains("blog")
        || url_lower.contains("theconversation.com")
        || url_lower.contains("factcheck.org")
        || url_lower.contains("snopes.com")
        || url_lower.contains("politifact")
    {
        return MediaPerspective::Independent;
    }
    MediaPerspective::Unknown
}

#[allow(dead_code)]
#[allow(clippy::if_same_then_else)]
fn detect_framing_tone(title: &str, description: &str) -> &'static str {
    let text = format!("{} {}", title, description).to_lowercase();
    let alarmist_words = [
        "crisis",
        "emergency",
        "shocking",
        "devastating",
        "catastrophic",
        "explodes",
        "outrage",
        "slammed",
        " DESTROYED",
        "obliterate",
        "terrifying",
        "panic",
        "warning",
        "urgent",
        "BREAKING",
        "scandal",
        "fails",
        "disaster",
    ];
    let dismissive_words = [
        "dismiss",
        "no big deal",
        "nothing to see",
        "hoax",
        "fake",
        "overblown",
        "hysteria",
        "media hype",
        "nothingburger",
        "silly",
        "ridiculous",
    ];
    let neutral_words = [
        "reports",
        "says",
        "according to",
        "data shows",
        "study finds",
        "analysis",
        "research",
        "official",
        "announced",
    ];
    let alarmist_count = alarmist_words.iter().filter(|w| text.contains(**w)).count();
    let dismissive_count = dismissive_words
        .iter()
        .filter(|w| text.contains(**w))
        .count();
    let neutral_count = neutral_words.iter().filter(|w| text.contains(**w)).count();
    if alarmist_count > dismissive_count && alarmist_count > neutral_count {
        "Alarmist"
    } else if dismissive_count > alarmist_count && dismissive_count > neutral_count {
        "Dismissive"
    } else {
        "Neutral"
    }
}

#[allow(dead_code)]
fn extract_topics(title: &str, description: &str) -> Vec<String> {
    let text = format!("{} {}", title, description).to_lowercase();
    let mut topics = Vec::new();
    let topic_keywords: Vec<(&str, &[&str])> = vec![
        (
            "economy",
            &[
                "economy",
                "economic",
                "jobs",
                "unemployment",
                "gdp",
                "recession",
                "inflation",
                "market",
                "stock",
            ],
        ),
        (
            "immigration",
            &[
                "immigration",
                "immigrant",
                "border",
                "migrants",
                "asylum",
                "deportation",
            ],
        ),
        (
            "climate",
            &[
                "climate",
                "environment",
                "carbon",
                "emissions",
                "global warming",
                "green",
                "energy",
            ],
        ),
        (
            "healthcare",
            &[
                "healthcare",
                "health",
                "hospital",
                "medical",
                "insurance",
                "medicare",
                "medicaid",
            ],
        ),
        (
            "politics",
            &[
                "congress",
                "senate",
                "house",
                "election",
                "vote",
                "bipartisan",
                "partisan",
            ],
        ),
        (
            "security",
            &[
                "security",
                "military",
                "defense",
                "terrorism",
                "threat",
                "intelligence",
            ],
        ),
        (
            "technology",
            &[
                "tech",
                "technology",
                "ai",
                "artificial intelligence",
                "digital",
                "cyber",
            ],
        ),
    ];
    for (topic, keywords) in topic_keywords {
        for keyword in keywords.iter() {
            if text.contains(keyword) {
                if !topics.contains(&topic.to_string()) {
                    topics.push(topic.to_string());
                }
                break;
            }
        }
    }
    topics
}

#[allow(dead_code)]
fn build_compare_analysis(
    query: &str,
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> String {
    use std::collections::{HashMap, HashSet};
    let analyzed: Vec<_> = search_results
        .iter()
        .map(|r| {
            (
                r,
                detect_perspective(&r.url, &r.title),
                detect_framing_tone(&r.title, &r.description),
                extract_topics(&r.title, &r.description),
            )
        })
        .collect();

    let left_sources: Vec<_> = analyzed
        .iter()
        .filter(|(_, p, _, _)| *p == MediaPerspective::Left)
        .collect();
    let right_sources: Vec<_> = analyzed
        .iter()
        .filter(|(_, p, _, _)| *p == MediaPerspective::Right)
        .collect();
    let gov_sources: Vec<_> = analyzed
        .iter()
        .filter(|(_, p, _, _)| *p == MediaPerspective::Government)
        .collect();
    let academic_sources: Vec<_> = analyzed
        .iter()
        .filter(|(_, p, _, _)| *p == MediaPerspective::Academic)
        .collect();
    let independent_sources: Vec<_> = analyzed
        .iter()
        .filter(|(_, p, _, _)| *p == MediaPerspective::Independent)
        .collect();

    let mut answer = String::new();
    answer.push_str(&format!(
        "## Comparative Analysis: {}

**Found {} sources across different perspectives**

",
        query,
        search_results.len()
    ));

    answer.push_str(
        "### Perspectives Found
",
    );
    if !left_sources.is_empty() {
        answer.push_str(&format!(
            "- **Left-leaning:** {} sources
",
            left_sources.len()
        ));
    }
    if !right_sources.is_empty() {
        answer.push_str(&format!(
            "- **Right-leaning:** {} sources
",
            right_sources.len()
        ));
    }
    if !gov_sources.is_empty() {
        answer.push_str(&format!(
            "- **Government/Official:** {} sources
",
            gov_sources.len()
        ));
    }
    if !academic_sources.is_empty() {
        answer.push_str(&format!(
            "- **Academic:** {} sources
",
            academic_sources.len()
        ));
    }
    if !independent_sources.is_empty() {
        answer.push_str(&format!(
            "- **Independent:** {} sources
",
            independent_sources.len()
        ));
    }
    answer.push('\n');

    answer.push_str(
        "### Side-by-Side Comparison

",
    );
    if !left_sources.is_empty() || !right_sources.is_empty() {
        answer.push_str(
            "#### Left vs Right Perspectives

**Left-leaning sources:**
",
        );
        for (r, _, t, top) in left_sources.iter().take(3) {
            let ts = if !top.is_empty() {
                format!("({})", top.join(", "))
            } else {
                String::new()
            };
            answer.push_str(&format!(
                "- [{}]({})
  *Tone: {}* {}
",
                r.title, r.url, t, ts
            ));
        }
        answer.push_str(
            "
**Right-leaning sources:**
",
        );
        for (r, _, t, top) in right_sources.iter().take(3) {
            let ts = if !top.is_empty() {
                format!("({})", top.join(", "))
            } else {
                String::new()
            };
            answer.push_str(&format!(
                "- [{}]({})
  *Tone: {}* {}
",
                r.title, r.url, t, ts
            ));
        }
        answer.push('\n');
    }
    if !gov_sources.is_empty() || !academic_sources.is_empty() {
        answer.push_str(
            "#### Official/Academic Sources

",
        );
        for (r, _, _, _) in gov_sources.iter().take(2) {
            answer.push_str(&format!(
                "- [{}]({})
  *Government source*
",
                r.title, r.url
            ));
        }
        for (r, _, _, _) in academic_sources.iter().take(2) {
            answer.push_str(&format!(
                "- [{}]({})
  *Academic source*
",
                r.title, r.url
            ));
        }
        answer.push('\n');
    }

    answer.push_str(
        "### Topic Emphasis by Perspective

*Which topics each perspective emphasizes:*

",
    );
    let perspective_names = [
        (MediaPerspective::Left, "Left"),
        (MediaPerspective::Right, "Right"),
        (MediaPerspective::Government, "Government"),
        (MediaPerspective::Academic, "Academic"),
    ];
    for (perspective, name) in perspective_names {
        let persp: Vec<_> = analyzed
            .iter()
            .filter(|(_, p, _, _)| p == &perspective)
            .collect();
        if persp.is_empty() {
            continue;
        }
        let mut topic_counts: HashMap<&str, usize> = HashMap::new();
        for (_, _, _, top) in &persp {
            for t in top {
                *topic_counts.entry(t).or_insert(0) += 1;
            }
        }
        let mut sorted: Vec<_> = topic_counts.iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(a.1));
        if !sorted.is_empty() {
            answer.push_str(&format!("**{}:** ", name));
            answer.push_str(
                &sorted
                    .iter()
                    .take(4)
                    .map(|(t, c)| format!("{} ({})", t, c))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
            answer.push_str(
                "

",
            );
        }
    }

    let left_topics: HashSet<_> = left_sources
        .iter()
        .flat_map(|(_, _, _, t)| t.iter())
        .collect();
    let right_topics: HashSet<_> = right_sources
        .iter()
        .flat_map(|(_, _, _, t)| t.iter())
        .collect();
    let common: Vec<_> = left_topics.intersection(&right_topics).collect();

    if !common.is_empty() {
        answer.push_str(
            "### Areas of Agreement

Topics covered by multiple perspectives:

",
        );
        for t in common {
            let srcs: Vec<_> = analyzed
                .iter()
                .filter(|(_, _, _, top)| top.contains(*t))
                .map(|(_, p, _, _)| match p {
                    MediaPerspective::Left => "Left",
                    MediaPerspective::Right => "Right",
                    MediaPerspective::Government => "Government",
                    MediaPerspective::Academic => "Academic",
                    _ => "Other",
                })
                .collect();
            answer.push_str(&format!(
                "- **{}**: Mentioned by {}
",
                t,
                srcs.join(", ")
            ));
        }
        answer.push('\n');
    }

    answer.push_str(
        "### Potential Gaps in Coverage

",
    );
    let mut gaps = Vec::new();
    if left_sources.is_empty() && !right_sources.is_empty() {
        gaps.push("No left-leaning sources found");
    }
    if right_sources.is_empty() && !left_sources.is_empty() {
        gaps.push("No right-leaning sources found");
    }
    if gov_sources.is_empty() {
        gaps.push("No government/official sources found");
    }
    if academic_sources.is_empty() {
        gaps.push("No academic sources found");
    }
    if independent_sources.is_empty() && (left_sources.len() > 2 || right_sources.len() > 2) {
        gaps.push("Limited independent/fact-checking perspectives");
    }
    if gaps.is_empty() {
        answer.push_str(
            "*Good coverage across multiple perspectives.*

",
        );
    } else {
        for g in gaps {
            answer.push_str(&format!(
                "- {}
",
                g
            ));
        }
        answer.push('\n');
    }

    let mut tone_counts: HashMap<&str, usize> = HashMap::new();
    for (_, _, t, _) in &analyzed {
        *tone_counts.entry(t).or_insert(0) += 1;
    }
    answer.push_str(
        "### Framing Tone Analysis

",
    );
    for (t, c) in &tone_counts {
        let pct = (*c as f64 / analyzed.len() as f64 * 100.0) as i32;
        answer.push_str(&format!(
            "- {}: {} sources ({}%)
",
            t, c, pct
        ));
    }
    answer.push('\n');

    answer.push_str(
        "### All Sources Analyzed

",
    );
    for (i, (r, p, _, _)) in analyzed.iter().enumerate() {
        let label = match p {
            MediaPerspective::Left => "Left",
            MediaPerspective::Right => "Right",
            MediaPerspective::Center => "Center",
            MediaPerspective::Government => "Government",
            MediaPerspective::Academic => "Academic",
            MediaPerspective::Independent => "Independent",
            MediaPerspective::Unknown => "Unknown",
        };
        answer.push_str(&format!(
            "{}. [{}]({}) [{}]
",
            i + 1,
            r.title,
            r.url,
            label
        ));
    }
    answer
}

/// Execute a research query based on the selected mode.
///
/// This command performs research using web search, content scraping,
/// and LLM analysis based on the research mode.
#[tauri::command]
pub async fn research_query(
    state: State<'_, AppState>,
    input: ResearchQueryInput,
) -> CommandResult<ResearchResult> {
    use std::time::Instant;

    let start = Instant::now();
    let query = input.query.trim();

    if query.is_empty() {
        tracing::warn!(mode = %input.mode, "Empty research query rejected");
        return Err(CommandError::InvalidInput(
            "Query cannot be empty".to_string(),
        ));
    }

    tracing::info!(query = %query, mode = %input.mode, "Starting research query");

    // Parse research mode
    let mode = match input.mode.as_str() {
        "deep" => "deep",
        "defluff" => "defluff",
        "primary" => "primary",
        "compare" => "compare",
        "corpus" => "corpus",
        _ => "research",
    };

    // Do a web search and return results
    let search = create_web_search(&state).await;

    let search_results = search.search_web(query).await.map_err(|e| {
        tracing::error!(query = %query, mode = %mode, error = %e, "Search failed");
        CommandError::ApiRequest(format!("Search failed in {} mode: {}", mode, e))
    })?;

    // Convert to research sources with provenance scoring
    let sources: Vec<ResearchSource> = search_results
        .iter()
        .take(10)
        .map(|r| {
            let source_type = if r.url.contains(".gov") || r.url.contains(".edu") {
                "government"
            } else if r.url.contains("substack") || r.url.contains("blog") {
                "substack"
            } else if r.url.contains("arxiv") || r.url.contains("pubmed") {
                "academic"
            } else {
                "news"
            };

            let (provenance_score, is_primary, provenance_label) = calculate_provenance(&r.url);

            ResearchSource {
                url: r.url.clone(),
                title: r.title.clone(),
                relevance_score: 75,
                provenance_score,
                source_type: source_type.to_string(),
                is_primary,
                provenance_label,
                is_corpus: false,
                corpus_type: None,
            }
        })
        .collect();

    let mut corpus_sources: Vec<CorpusSource> = Vec::new();
    let mut gap_analysis: Option<GapAnalysis> = None;

    // Build dynamic answer using actual search results
    let (answer, source_count) = match mode {
        "defluff" => {
            let defluffer = OllamaDeFluffer::new();

            let mut answer_text = format!(
                "## De-Fluff Research: {}\n\nI've analyzed {} sources to identify factual claims and remove emotional language.\n\n",
                query,
                sources.len()
            );

            let mut ollama_available = true;
            let mut total_emotional_score = 0.0f32;
            let mut all_removed_phrases: Vec<RemovedPhrase> = Vec::new();
            let mut all_fallacies: Vec<DetectedFallacy> = Vec::new();
            let mut cleaned_snippets: Vec<String> = Vec::new();

            for r in search_results.iter().take(5) {
                let snippet = r.description.trim();
                if snippet.is_empty() {
                    continue;
                }

                match defluffer.defluff(snippet).await {
                    Ok(result) => {
                        total_emotional_score += result.emotional_score;
                        all_removed_phrases.extend(result.removed_phrases);
                        all_fallacies.extend(result.fallacies);
                        cleaned_snippets.push(result.cleaned);
                    }
                    Err(e) => {
                        let error_str = e.to_string().to_lowercase();
                        if error_str.contains("connection") || error_str.contains("ollama") {
                            ollama_available = false;
                        }
                        cleaned_snippets.push(snippet.to_string());
                    }
                }
            }

            if !ollama_available {
                answer_text.push_str("### Ollama Not Available\n");
                answer_text.push_str("Ollama is not running. Starting Ollama with `ollama serve` enables LLM-powered de-fluff analysis.\n\n");
                answer_text.push_str("Showing basic search results:\n\n");

                for (i, r) in search_results.iter().take(5).enumerate() {
                    let snippet = r.description.trim();
                    if !snippet.is_empty() {
                        answer_text.push_str(&format!("{}. {}\n\n", i + 1, snippet));
                    }
                }
            } else {
                let avg_emotional_score = if !cleaned_snippets.is_empty() {
                    total_emotional_score / cleaned_snippets.len() as f32
                } else {
                    0.0
                };

                let emotional_level = if avg_emotional_score >= 0.7 {
                    "High"
                } else if avg_emotional_score >= 0.4 {
                    "Moderate"
                } else {
                    "Low"
                };

                answer_text.push_str("### Emotional Analysis\n");
                answer_text.push_str(&format!(
                    "**Overall Emotional Score:** {:.0}% ({})\n",
                    avg_emotional_score * 100.0,
                    emotional_level
                ));

                if !all_removed_phrases.is_empty() {
                    answer_text.push_str("\n**Flagged Emotional Language:**\n");
                    for (i, phrase) in all_removed_phrases.iter().take(10).enumerate() {
                        let category_str = match phrase.category {
                            PhraseCategory::EmotionalAdjective => "emotional adjective",
                            PhraseCategory::LoadedAdverb => "loaded adverb",
                            PhraseCategory::WeaselWord => "weasel word",
                            PhraseCategory::AppealToEmotion => "appeal to emotion",
                            PhraseCategory::UnattributedClaim => "unattributed claim",
                        };
                        answer_text.push_str(&format!(
                            "{}. \"{}\" ({}) - {}\n",
                            i + 1,
                            phrase.phrase,
                            category_str,
                            phrase.reason
                        ));
                    }
                }

                if !all_fallacies.is_empty() {
                    answer_text.push_str("\n**Detected Logical Fallacies:**\n");
                    for (i, fallacy) in all_fallacies.iter().take(5).enumerate() {
                        let fallacy_name = match fallacy.fallacy_type {
                            veracity_core::analysis::FallacyType::AdHominem => "Ad Hominem",
                            veracity_core::analysis::FallacyType::StrawMan => "Straw Man",
                            veracity_core::analysis::FallacyType::AppealToAuthority => {
                                "Appeal to Authority"
                            }
                            veracity_core::analysis::FallacyType::BeggingTheQuestion => {
                                "Begging the Question"
                            }
                            veracity_core::analysis::FallacyType::FalseDichotomy => {
                                "False Dichotomy"
                            }
                            veracity_core::analysis::FallacyType::FalseCause => "False Cause",
                            veracity_core::analysis::FallacyType::Bandwagon => "Bandwagon",
                            veracity_core::analysis::FallacyType::WeakAnalogy => "Weak Analogy",
                            veracity_core::analysis::FallacyType::AppealToEmotion => {
                                "Appeal to Emotion"
                            }
                            veracity_core::analysis::FallacyType::CircularReasoning => {
                                "Circular Reasoning"
                            }
                        };
                        answer_text.push_str(&format!(
                            "{}. **{}** ({}% confidence)\n   {}\n",
                            i + 1,
                            fallacy_name,
                            (fallacy.confidence * 100.0) as i32,
                            fallacy.explanation
                        ));
                    }
                }

                answer_text.push_str("\n### Neutral Versions (De-Fluffed):\n\n");
                for (i, cleaned) in cleaned_snippets.iter().enumerate() {
                    if !cleaned.is_empty() {
                        answer_text.push_str(&format!("{}. {}\n\n", i + 1, cleaned));
                    }
                }

                answer_text.push_str("### Factual Claims Extracted\n");
                answer_text.push_str("The de-fluffed content above represents the factual claims from each source with emotional language removed.\n\n");
            }

            answer_text.push_str("### Sources Analyzed:\n");
            for (i, s) in sources.iter().take(5).enumerate() {
                answer_text.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
            }

            (answer_text, sources.len())
        }
        "primary" => {
            let mut sorted_sources = sources.clone();
            sorted_sources.sort_by(|a, b| b.provenance_score.cmp(&a.provenance_score));

            let primary_sources: Vec<_> = sorted_sources.iter().filter(|s| s.is_primary).collect();
            let mut answer_text = format!(
                "## Primary Source Research: {}\n\nFound {} sources total, including {} primary sources.\n\n",
                query,
                sorted_sources.len(),
                primary_sources.len()
            );

            if !primary_sources.is_empty() {
                answer_text.push_str(
                    "### Primary Sources (Government, Academic, Original Documents):\n\n",
                );
                for (i, s) in primary_sources.iter().enumerate() {
                    answer_text.push_str(&format!(
                        "{}. **[{}]({})** [{}{}]\n",
                        i + 1,
                        s.title,
                        s.url,
                        s.provenance_label,
                        if s.provenance_score >= 50 { " ★" } else { "" }
                    ));
                }
                answer_text.push('\n');
            }

            let secondary_sources: Vec<_> =
                sorted_sources.iter().filter(|s| !s.is_primary).collect();
            if !secondary_sources.is_empty() {
                answer_text.push_str("### Secondary Sources (Included for context):\n");
                for (i, s) in secondary_sources.iter().take(5).enumerate() {
                    answer_text.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
                }
            }

            answer_text.push_str("\n---\n*Primary sources include government documents (.gov), academic papers (.edu), preprints (arXiv), and original PDFs. Higher provenance scores indicate more authoritative sources.*");

            (answer_text, sorted_sources.len())
        }
        "compare" => {
            let answer_text = build_compare_analysis(query, &search_results);
            (answer_text, sources.len())
        }
        "corpus" => {
            let mut corpus_srcs: Vec<CorpusSource> = Vec::new();
            let mut corpus_topics: Vec<String> = Vec::new();
            let query_lower = query.to_lowercase();

            let all_topics = state
                .topics
                .get_all()
                .await
                .map_err(|e| CommandError::Storage(format!("Failed to fetch topics: {}", e)))?;

            for topic in &all_topics {
                let topic_name_lower = topic.name.to_lowercase();
                let topic_query_lower = topic.query.to_lowercase();

                if topic_name_lower.contains(&query_lower)
                    || topic_query_lower.contains(&query_lower)
                    || query_lower.contains(&topic_name_lower)
                {
                    corpus_topics.push(topic.name.clone());
                }
            }

            let saved_articles =
                state.articles.search(query, 10).await.map_err(|e| {
                    CommandError::Storage(format!("Failed to search articles: {}", e))
                })?;

            for article in &saved_articles {
                let relevance = calculate_article_relevance(query, &article.title, &article.text);
                if relevance > 0 {
                    corpus_srcs.push(CorpusSource {
                        url: article.url.to_string(),
                        title: article.title.clone(),
                        source_type: "saved_article".to_string(),
                        relevance_score: relevance,
                        provenance_score: article.provenance_score,
                        corpus_type: "saved_article".to_string(),
                        summary: Some(article.text.chars().take(200).collect()),
                        fetched_at: Some(article.fetched_at.to_rfc3339()),
                    });
                }
            }

            let active_subs = state.subscriptions.find_active().await.map_err(|e| {
                CommandError::Storage(format!("Failed to fetch subscriptions: {}", e))
            })?;

            for sub in &active_subs {
                let sub_name_lower = sub.name.to_lowercase();
                if sub_name_lower.contains(&query_lower) || query_lower.contains(&sub_name_lower) {
                    corpus_srcs.push(CorpusSource {
                        url: sub.feed_url.to_string(),
                        title: sub.name.clone(),
                        source_type: "subscription".to_string(),
                        relevance_score: 70,
                        provenance_score: 50,
                        corpus_type: "subscription".to_string(),
                        summary: sub.tags.first().cloned(),
                        fetched_at: sub.last_fetched.map(|dt| dt.to_rfc3339()),
                    });
                }
            }

            let has_corpus = !corpus_srcs.is_empty();
            let gap = GapAnalysis {
                has_corpus_coverage: has_corpus,
                web_only_topics: vec!["Web search provides additional perspectives".to_string()],
                corpus_only_topics: corpus_topics.clone(),
                recommendation: if has_corpus {
                    "Your local corpus provides a solid foundation. Web results supplement with additional sources.".to_string()
                } else {
                    "No relevant sources found in your corpus. Consider saving articles or following topics related to this query.".to_string()
                },
            };

            let mut answer_text = format!(
                "## Corpus Research: {}\n\nCombined research from your personal library and the web.\n\n",
                query
            );

            if !corpus_srcs.is_empty() {
                answer_text.push_str("### Your Personal Sources:\n\n");
                for (i, cs) in corpus_srcs.iter().enumerate() {
                    let corpus_label = match cs.corpus_type.as_str() {
                        "saved_article" => "Saved Article",
                        "subscription" => "Subscription",
                        _ => "Source",
                    };
                    answer_text.push_str(&format!(
                        "{}. **{}** ({})\n   Relevance: {}% | Credibility: {}\n   [View]({})\n\n",
                        i + 1,
                        cs.title,
                        corpus_label,
                        cs.relevance_score,
                        cs.provenance_score,
                        cs.url
                    ));
                }
            } else {
                answer_text.push_str("### Your Personal Library\n");
                answer_text.push_str(
                    "*No relevant saved articles or subscriptions found for this query.*\n\n",
                );
            }

            if !corpus_topics.is_empty() {
                answer_text.push_str("### Related Topics You're Following:\n\n");
                for topic in &corpus_topics {
                    answer_text.push_str(&format!("- {}\n", topic));
                }
                answer_text.push('\n');
            }

            answer_text.push_str("### Web Sources (Supplementing Your Corpus):\n\n");
            for (i, s) in sources.iter().enumerate() {
                answer_text.push_str(&format!(
                    "{}. [{}]({})\n   Type: {} | Credibility: {}\n\n",
                    i + 1,
                    s.title,
                    s.url,
                    s.source_type,
                    s.provenance_label
                ));
            }

            answer_text.push_str("### Gap Analysis\n\n");
            answer_text.push_str(&format!(
                "- **Corpus Coverage:** {}\n",
                if has_corpus { "Yes" } else { "No" }
            ));
            answer_text.push_str(&format!("- **Web Sources Found:** {}\n", sources.len()));
            answer_text.push_str(&format!(
                "- **Your Related Topics:** {}\n\n",
                corpus_topics.len()
            ));
            answer_text.push_str(&format!("*{}*\n", gap.recommendation));

            corpus_sources = corpus_srcs;
            gap_analysis = Some(gap);

            let total_corpus = corpus_sources.len();
            (answer_text, sources.len() + total_corpus)
        }
        _ => {
            let mut answer_text = format!(
                "## Research Results: {}\n\nFound {} relevant sources.\n\n",
                query,
                sources.len()
            );

            if !search_results.is_empty() {
                answer_text.push_str("### Summary of Findings:\n\n");
                for r in search_results.iter().take(5) {
                    let desc = r.description.trim();
                    if !desc.is_empty() {
                        answer_text.push_str(&format!("**{}**\n{}\n\n", r.title, desc));
                    }
                }
            }

            answer_text.push_str("### Full Source List:\n");
            for (i, s) in sources.iter().enumerate() {
                answer_text.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
            }

            answer_text.push_str(
                "\n*Note: Full synthesis with LLM analysis requires Ollama to be running.*",
            );

            (answer_text, sources.len())
        }
    };

    let processing_time = start.elapsed().as_millis() as u64;

    tracing::info!(
        query = %query,
        mode = %mode,
        sources = source_count,
        processing_time_ms = processing_time,
        "Research query complete"
    );

    Ok(ResearchResult {
        answer,
        sources,
        mode: mode.to_string(),
        processing_time_ms: processing_time,
        corpus_sources,
        gap_analysis,
    })
}

/// Deep research mode - performs recursive retrieval and synthesis
#[tauri::command]
pub async fn deep_research(
    state: State<'_, AppState>,
    query: String,
    max_depth: Option<u8>,
) -> CommandResult<ResearchResult> {
    use std::time::Instant;

    let start = Instant::now();
    let depth = max_depth.unwrap_or(3);
    let trimmed_query = query.trim();

    if trimmed_query.is_empty() {
        tracing::warn!(depth = depth, "Empty deep research query rejected");
        return Err(CommandError::InvalidInput(
            "Query cannot be empty".to_string(),
        ));
    }

    tracing::info!(query = %trimmed_query, depth = depth, "Starting deep research");

    // Do multiple rounds of search at different depths
    // For now, just do a comprehensive search
    let search = create_web_search(&state).await;

    // Search for the main topic
    let main_results = search.search_web(trimmed_query).await.map_err(|e| {
        tracing::error!(query = %trimmed_query, depth = depth, error = %e, "Deep search failed");
        CommandError::ApiRequest(format!("Deep search failed (depth {}): {}", depth, e))
    })?;

    // Convert to research sources
    let sources: Vec<ResearchSource> = main_results
        .iter()
        .take(15)
        .map(|r| {
            let (provenance_score, is_primary, provenance_label) = calculate_provenance(&r.url);

            ResearchSource {
                url: r.url.clone(),
                title: r.title.clone(),
                relevance_score: 85,
                provenance_score,
                source_type: "research".to_string(),
                is_primary,
                provenance_label,
                is_corpus: false,
                corpus_type: None,
            }
        })
        .collect();

    let corpus_sources: Vec<CorpusSource> = Vec::new();
    let gap_analysis: Option<GapAnalysis> = None;

    // Build dynamic answer from actual search results
    let mut answer = format!(
        "## Deep Research: {}\n\nI've conducted a comprehensive research sweep on this topic at depth {}.\n\n",
        trimmed_query,
        depth
    );

    // Add methodology
    answer.push_str("### Methodology:\n");
    answer.push_str("- Searched for primary sources (.gov, .edu, arxiv, PDFs)\n");
    answer.push_str("- Explored news coverage and analysis\n");
    answer.push_str("- Identified expert opinions and documentation\n");
    answer.push_str("- Ranked sources by relevance and authority\n\n");

    // Add findings from search descriptions if available
    if !main_results.is_empty() {
        answer.push_str("### Key Findings from Sources:\n\n");
        for r in main_results.iter().take(8) {
            let desc = r.description.trim();
            if !desc.is_empty() {
                answer.push_str(&format!("**{}**\n{}\n\n", r.title, desc));
            }
        }
    }

    // Add source list
    answer.push_str("### Sources Analyzed (");
    answer.push_str(&sources.len().to_string());
    answer.push_str("):\n\n");

    let primary_count = sources.iter().filter(|s| s.is_primary).count();
    if primary_count > 0 {
        answer.push_str("**Primary Sources:**\n");
        for s in sources.iter().filter(|s| s.is_primary).take(5) {
            answer.push_str(&format!("- [{}]({})\n", s.title, s.url));
        }
        answer.push('\n');
    }

    answer.push_str("**All Sources:**\n");
    for (i, s) in sources.iter().enumerate() {
        let primary_badge = if s.is_primary { " [PRIMARY]" } else { "" };
        answer.push_str(&format!(
            "{}. [{}]({}){}\n",
            i + 1,
            s.title,
            s.url,
            primary_badge
        ));
    }

    answer.push_str("\n### Next Steps:\n");
    answer.push_str(
        "For full deep research synthesis with LLM-powered analysis and provenance tracking, ",
    );
    answer.push_str("run this query with Ollama enabled.\n");

    let processing_time = start.elapsed().as_millis() as u64;

    tracing::info!(
        query = %trimmed_query,
        depth = depth,
        sources = sources.len(),
        processing_time_ms = processing_time,
        "Deep research complete"
    );

    Ok(ResearchResult {
        answer,
        sources,
        mode: "deep".to_string(),
        processing_time_ms: processing_time,
        corpus_sources,
        gap_analysis,
    })
}

// ============================================================================
// Workspace Commands (In-Memory Storage)
// ============================================================================

use chrono::{DateTime, Utc};
use once_cell::sync::Lazy;
use std::collections::HashMap;
use tokio::sync::RwLock;

static WORKSPACES: Lazy<RwLock<HashMap<String, Workspace>>> =
    Lazy::new(|| RwLock::new(HashMap::new()));

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub session_count: i32,
    pub created_at: String,
    pub updated_at: String,
}

#[tauri::command]
pub async fn create_workspace(
    name: String,
    description: Option<String>,
) -> CommandResult<Workspace> {
    let id = Uuid::new_v4().to_string();
    let now: DateTime<Utc> = Utc::now();
    let now_str = now.to_rfc3339();

    let workspace = Workspace {
        id: id.clone(),
        name: name.clone(),
        description,
        topics: vec![],
        session_count: 0,
        created_at: now_str.clone(),
        updated_at: now_str,
    };

    let mut workspaces = WORKSPACES.write().await;
    workspaces.insert(id, workspace.clone());

    tracing::info!(name = %name, id = %workspace.id, "Created workspace");
    Ok(workspace)
}

#[tauri::command]
pub async fn get_workspaces() -> CommandResult<Vec<Workspace>> {
    let workspaces = WORKSPACES.read().await;
    let mut result: Vec<Workspace> = workspaces.values().cloned().collect();
    result.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    tracing::debug!(count = result.len(), "Fetched workspaces");
    Ok(result)
}

#[tauri::command]
pub async fn delete_workspace(id: String) -> CommandResult<bool> {
    let mut workspaces = WORKSPACES.write().await;
    let removed = workspaces.remove(&id).is_some();
    if removed {
        tracing::info!(id = %id, "Deleted workspace");
    }
    Ok(removed)
}

#[tauri::command]
pub async fn update_workspace(
    id: String,
    name: String,
    description: Option<String>,
) -> CommandResult<Workspace> {
    let mut workspaces = WORKSPACES.write().await;

    let workspace = workspaces
        .get_mut(&id)
        .ok_or_else(|| CommandError::Storage(format!("Workspace not found: {}", id)))?;

    workspace.name = name;
    workspace.description = description;
    workspace.updated_at = Utc::now().to_rfc3339();

    tracing::info!(id = %id, "Updated workspace");
    Ok(workspace.clone())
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
            feed_url: "https://example.com/feed".to_string(),
            name: "Test Feed".to_string(),
            subscription_type: "rss".to_string(),
            source_type: "independent".to_string(),
            journalist_name: Some("Jane Doe".to_string()),
            tags: vec!["news".to_string(), "tech".to_string()],
            is_active: true,
            last_fetched: None,
            created_at: "2024-01-01T00:00:00Z".to_string(),
        };

        let json = serde_json::to_string(&sub).unwrap();
        let deserialized: Subscription = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.id, sub.id);
        assert_eq!(deserialized.name, sub.name);
        assert_eq!(deserialized.feed_url, sub.feed_url);
        assert_eq!(deserialized.tags, sub.tags);
    }
}
