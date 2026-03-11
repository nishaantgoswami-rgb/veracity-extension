//! Feed discovery and web search service operations.
//!
//! Note: `search_and_discover` uses `tokio::mpsc` channels for streaming results.
//! Desktop wraps this with `app.emit()`, web API wraps with SSE.

use url::Url;
use veracity_core::{
    discovery::{FeedCatalog, FeedFinder, WebSearch},
    CatalogEntry, Category,
};

use crate::error::{ServiceError, ServiceResult};
use crate::state::{AppSettings, ServiceState};
use crate::types::{
    CategorizedWebResults, CategoryInfo, DiscoveredFeedInfo, DiscoveredSourceInfo,
    SourceDiscoveryResult, WebSearchResultInfo,
};

/// Search the curated feed catalog by name or keyword.
pub async fn search_feeds(query: &str) -> ServiceResult<Vec<CatalogEntry>> {
    let catalog = FeedCatalog::new();
    let results = catalog.search(query);
    tracing::debug!(query = %query, results = results.len(), "Feed catalog search");
    Ok(results.into_iter().cloned().collect())
}

/// Get all feeds in a category.
pub async fn get_feeds_by_category(category: &str) -> ServiceResult<Vec<CatalogEntry>> {
    let catalog = FeedCatalog::new();
    let cat = match category {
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
pub async fn get_featured_feeds() -> ServiceResult<Vec<CatalogEntry>> {
    let catalog = FeedCatalog::new();
    let featured = catalog.featured();
    tracing::debug!(count = featured.len(), "Returning featured feeds");
    Ok(featured.into_iter().cloned().collect())
}

/// Get all available categories.
pub async fn get_categories() -> ServiceResult<Vec<CategoryInfo>> {
    let categories = Category::all()
        .iter()
        .map(|c| CategoryInfo {
            id: format!("{:?}", c).to_lowercase(),
            name: c.display_name().to_string(),
        })
        .collect();
    Ok(categories)
}

/// Auto-discover RSS feeds from a website URL.
pub async fn discover_feeds(url: &str) -> ServiceResult<Vec<DiscoveredFeedInfo>> {
    let parsed_url =
        Url::parse(url).map_err(|e| ServiceError::InvalidUrl(format!("{}: {}", url, e)))?;

    let finder = FeedFinder::new();
    let feeds = finder
        .discover(parsed_url.as_str())
        .await
        .map_err(|e| ServiceError::FeedFetch(format!("Feed discovery failed: {}", e)))?;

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

/// Search the web for news sources.
pub async fn search_web(
    state: &ServiceState,
    query: &str,
) -> ServiceResult<Vec<WebSearchResultInfo>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }

    let search = create_web_search_from_settings(&*state.settings.read().await);
    let results = search
        .search_source(query)
        .await
        .map_err(|e| ServiceError::ApiRequest(format!("Web search failed: {}", e)))?;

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

/// Callback type for streaming discovered sources.
pub type DiscoveryCallback = Box<dyn Fn(&DiscoveredSourceInfo) + Send + Sync>;

/// Search and discover: combined catalog + web + feed discovery.
///
/// Uses `tokio::mpsc` channels for streaming results. The caller provides a callback
/// for each discovered source (desktop: app.emit, web: SSE).
pub async fn search_and_discover(
    state: &ServiceState,
    query: &str,
    include_web_search: bool,
    on_source_discovered: Option<DiscoveryCallback>,
) -> ServiceResult<SourceDiscoveryResult> {
    tracing::info!(query = %query, include_web_search, "Starting search_and_discover");

    let catalog = FeedCatalog::new();
    let catalog_results: Vec<CatalogEntry> = catalog.search(query).into_iter().cloned().collect();

    let mut categorized_results = CategorizedWebResults::default();

    if include_web_search && !query.trim().is_empty() {
        let search = create_web_search_from_settings(&*state.settings.read().await);

        match search.search_categorized(query).await {
            Ok(categorized) => {
                tracing::info!(
                    official = categorized.official.len(),
                    news = categorized.news.len(),
                    "Categorized search complete, discovering feeds..."
                );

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

                let (tx, mut rx) = tokio::sync::mpsc::channel::<(DiscoveredSourceInfo, String)>(16);

                for (result, cat) in all_results {
                    let tx = tx.clone();
                    let finder = FeedFinder::new();
                    tokio::spawn(async move {
                        if let Some(info) = discover_feeds_for_result(&finder, result).await {
                            let _ = tx.send((info, cat)).await;
                        }
                    });
                }
                drop(tx);

                while let Some((info, cat)) = rx.recv().await {
                    if let Some(ref callback) = on_source_discovered {
                        callback(&info);
                    }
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

                let search_results = match search.search_news_sources(query).await {
                    Ok(results) => results,
                    Err(_) => search.search_source(query).await.unwrap_or_default(),
                };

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
                    if let Some(ref callback) = on_source_discovered {
                        callback(&info);
                    }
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

    Ok(SourceDiscoveryResult {
        catalog_results,
        web_results: categorized_results,
    })
}

// --- Internal helpers ---

/// Create a WebSearch instance from settings.
pub fn create_web_search_from_settings(settings: &AppSettings) -> WebSearch {
    let provider = &settings.search_provider;

    if provider == "duckduckgo" {
        return WebSearch::with_duckduckgo();
    }

    let searxng_url = settings.searxng_url.as_deref().unwrap_or("");
    if !searxng_url.is_empty() {
        return WebSearch::with_searxng(searxng_url);
    }

    if provider == "veracity_cloud" {
        return WebSearch::new();
    }

    WebSearch::with_duckduckgo()
}

async fn discover_feeds_for_result(
    finder: &FeedFinder,
    result: veracity_core::discovery::WebSearchResult,
) -> Option<DiscoveredSourceInfo> {
    let feeds = match tokio::time::timeout(
        std::time::Duration::from_secs(8),
        finder.discover(&result.url),
    )
    .await
    {
        Ok(Ok(feeds)) if !feeds.is_empty() => Some(feeds),
        Ok(Ok(_)) => None,
        Ok(Err(e)) => {
            tracing::debug!(url = %result.url, error = %e, "Feed discovery failed");
            None
        }
        Err(_) => {
            tracing::debug!(url = %result.url, "Feed discovery timed out");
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
        supports_web_scrape: true,
    })
}
