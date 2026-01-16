//! Search API for Veracity
//!
//! Provides enriched search results with:
//! - Web search via SearXNG backend
//! - Auto RSS feed detection
//! - Source categorization
//! - Caching for popular queries

use anyhow::{Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::RwLock;

/// Search result from our API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    /// Website title
    pub title: String,
    /// Website URL  
    pub url: String,
    /// Description snippet
    pub description: String,
    /// Detected category
    #[serde(default)]
    pub category: SourceCategory,
    /// Detected RSS/Atom feed URL (if found)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feed_url: Option<String>,
}

/// Category of a discovered source
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum SourceCategory {
    /// Official company/organization site
    Official,
    /// News publication
    News,
    /// Blog or personal site
    Blog,
    /// Community or forum
    Community,
    /// Documentation or knowledge base
    Documentation,
    /// Social media or aggregator
    Social,
    /// Unknown/other
    #[default]
    Other,
}

/// Search API response
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    /// The query that was searched
    pub query: String,
    /// Search results
    pub results: Vec<SearchResult>,
    /// Total number of results
    pub count: usize,
    /// Whether results came from cache
    pub cached: bool,
}

/// SearXNG response format
#[derive(Debug, Deserialize)]
struct SearXNGResponse {
    results: Vec<SearXNGResult>,
}

#[derive(Debug, Deserialize)]
struct SearXNGResult {
    title: String,
    url: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    snippet: Option<String>,
}

/// Cache entry for search results
struct CacheEntry {
    response: SearchResponse,
    expires_at: std::time::Instant,
}

/// Search service that wraps SearXNG
pub struct SearchService {
    client: Client,
    searxng_url: String,
    cache: Arc<RwLock<HashMap<String, CacheEntry>>>,
    cache_ttl: Duration,
}

impl SearchService {
    /// Create a new search service
    pub fn new(searxng_url: String) -> Self {
        Self {
            client: Client::builder()
                .user_agent("Veracity/1.0")
                .timeout(Duration::from_secs(15))
                .build()
                .expect("Failed to create HTTP client"),
            searxng_url,
            cache: Arc::new(RwLock::new(HashMap::new())),
            cache_ttl: Duration::from_secs(300), // 5 minute cache
        }
    }

    /// Search for a query
    pub async fn search(
        &self,
        query: &str,
        limit: usize,
        category: Option<&str>,
    ) -> Result<SearchResponse> {
        let cache_key = format!("{}:{}:{}", query, limit, category.unwrap_or("general"));

        // Check cache first
        {
            let cache = self.cache.read().await;
            if let Some(entry) = cache.get(&cache_key) {
                if entry.expires_at > std::time::Instant::now() {
                    tracing::debug!(query = %query, "Cache hit");
                    let mut response = entry.response.clone();
                    response.cached = true;
                    return Ok(response);
                }
            }
        }

        // Query SearXNG
        let results = self.query_searxng(query, limit, category).await?;

        let response = SearchResponse {
            query: query.to_string(),
            count: results.len(),
            results,
            cached: false,
        };

        // Update cache
        {
            let mut cache = self.cache.write().await;
            cache.insert(
                cache_key,
                CacheEntry {
                    response: response.clone(),
                    expires_at: std::time::Instant::now() + self.cache_ttl,
                },
            );

            // Clean up old entries (simple LRU)
            if cache.len() > 1000 {
                let now = std::time::Instant::now();
                cache.retain(|_, v| v.expires_at > now);
            }
        }

        Ok(response)
    }

    /// Query SearXNG backend
    async fn query_searxng(
        &self,
        query: &str,
        limit: usize,
        category: Option<&str>,
    ) -> Result<Vec<SearchResult>> {
        let category = category.unwrap_or("general");
        let search_url = format!(
            "{}/search?q={}&format=json&categories={}",
            self.searxng_url.trim_end_matches('/'),
            urlencoding::encode(query),
            category
        );

        tracing::debug!(url = %search_url, "Querying SearXNG");

        let response = self
            .client
            .get(&search_url)
            .send()
            .await
            .context("Failed to query SearXNG")?;

        if !response.status().is_success() {
            anyhow::bail!("SearXNG returned status {}", response.status());
        }

        let searxng_response: SearXNGResponse = response
            .json()
            .await
            .context("Failed to parse SearXNG response")?;

        let results: Vec<SearchResult> = searxng_response
            .results
            .into_iter()
            .take(limit)
            .map(|r| {
                let category = categorize_url(&r.url);
                SearchResult {
                    title: r.title,
                    url: r.url,
                    description: r.content.or(r.snippet).unwrap_or_default(),
                    category,
                    feed_url: None, // TODO: Add feed detection
                }
            })
            .collect();

        Ok(results)
    }

    /// Test connection to SearXNG
    pub async fn test_connection(&self) -> Result<bool> {
        let test_url = format!(
            "{}/search?q=test&format=json",
            self.searxng_url.trim_end_matches('/')
        );

        match self.client.get(&test_url).send().await {
            Ok(resp) => Ok(resp.status().is_success()),
            Err(_) => Ok(false),
        }
    }
}

/// Categorize a URL based on domain patterns
fn categorize_url(url: &str) -> SourceCategory {
    let url_lower = url.to_lowercase();

    // News sites
    let news_domains = [
        "reuters.com",
        "apnews.com",
        "bbc.com",
        "bbc.co.uk",
        "nytimes.com",
        "washingtonpost.com",
        "theguardian.com",
        "cnn.com",
        "foxnews.com",
        "nbcnews.com",
        "cbsnews.com",
        "news.yahoo.com",
        "news.google.com",
        "msn.com/news",
        "hindustantimes.com",
        "timesofindia.com",
        "ndtv.com",
        "thehindu.com",
        "indianexpress.com",
        "economictimes.com",
        "aljazeera.com",
        "france24.com",
        "dw.com",
        "rt.com",
    ];

    for domain in news_domains {
        if url_lower.contains(domain) {
            return SourceCategory::News;
        }
    }

    // Blog platforms
    let blog_patterns = [
        "medium.com",
        "substack.com",
        "wordpress.com",
        "blogger.com",
        "ghost.io",
        "hashnode.dev",
        "dev.to",
        "mirror.xyz",
    ];

    for pattern in blog_patterns {
        if url_lower.contains(pattern) {
            return SourceCategory::Blog;
        }
    }

    // Community/Social
    let community_patterns = [
        "reddit.com",
        "news.ycombinator.com",
        "lobste.rs",
        "twitter.com",
        "x.com",
        "facebook.com",
        "linkedin.com",
        "discord.com",
        "slack.com",
        "telegram.org",
    ];

    for pattern in community_patterns {
        if url_lower.contains(pattern) {
            return SourceCategory::Community;
        }
    }

    // Documentation
    let docs_patterns = [
        "docs.",
        "documentation.",
        "wiki.",
        "readme.",
        "github.com",
        "gitlab.com",
        "bitbucket.org",
    ];

    for pattern in docs_patterns {
        if url_lower.contains(pattern) {
            return SourceCategory::Documentation;
        }
    }

    // Official (company domains often have these patterns)
    if url_lower.contains(".gov") || url_lower.contains(".edu") || url_lower.contains(".org") {
        return SourceCategory::Official;
    }

    SourceCategory::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_categorize_url() {
        assert_eq!(
            categorize_url("https://www.reuters.com/article"),
            SourceCategory::News
        );
        assert_eq!(
            categorize_url("https://medium.com/@user/post"),
            SourceCategory::Blog
        );
        assert_eq!(
            categorize_url("https://reddit.com/r/technology"),
            SourceCategory::Community
        );
        assert_eq!(
            categorize_url("https://docs.rust-lang.org/"),
            SourceCategory::Documentation
        );
        assert_eq!(
            categorize_url("https://whitehouse.gov/news"),
            SourceCategory::Official
        );
        assert_eq!(
            categorize_url("https://example.com/page"),
            SourceCategory::Other
        );
    }
}
