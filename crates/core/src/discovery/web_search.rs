//! Web search for discovering news sources
//!
//! Uses a search API for web searches with fallback to direct URL pattern matching.
//! Supports:
//! - Veracity cloud search service (default)
//! - Self-hosted SearXNG instance (user configurable)
//! - Direct URL pattern matching (fallback)

use anyhow::{Context, Result};
use reqwest::Client;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::time::sleep;

/// Default Veracity search API endpoint
const VERACITY_SEARCH_API: &str = "https://api.veracity.life/v1/search";

/// Delay between consecutive search requests
const SEARCH_REQUEST_DELAY_MS: u64 = 300;

/// Maximum number of results to return from a search
const MAX_SEARCH_RESULTS: usize = 10;

/// Maximum news sources to return
const MAX_NEWS_SOURCES: usize = 8;

/// Maximum blog sources to return
const MAX_BLOG_SOURCES: usize = 5;

/// Maximum community sources to return
const MAX_COMMUNITY_SOURCES: usize = 3;

/// Maximum redirect hops to follow
const MAX_REDIRECTS: usize = 5;

/// Category of a discovered source
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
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

/// A web search result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebSearchResult {
    /// Website title
    pub title: String,
    /// Website URL
    pub url: String,
    /// Description snippet
    pub description: String,
    /// Detected category of this source
    #[serde(default)]
    pub category: SourceCategory,
}

/// Categorized search results
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CategorizedResults {
    /// Official sources (company sites, documentation)
    pub official: Vec<WebSearchResult>,
    /// News publications
    pub news: Vec<WebSearchResult>,
    /// Blogs and personal sites
    pub blogs: Vec<WebSearchResult>,
    /// Community sites (forums, Reddit, etc.)
    pub community: Vec<WebSearchResult>,
    /// Other/uncategorized
    pub other: Vec<WebSearchResult>,
}

/// Search API JSON response (compatible with SearXNG format)
#[derive(Debug, Deserialize)]
struct SearchApiResponse {
    results: Vec<SearchApiResult>,
}

#[derive(Debug, Deserialize)]
struct SearchApiResult {
    title: String,
    url: String,
    content: Option<String>,
    #[serde(default)]
    snippet: Option<String>,
}

/// Search provider configuration
#[derive(Debug, Clone, Default)]
pub enum SearchProvider {
    /// Veracity cloud search service (default)
    #[default]
    VeracityCloud,
    /// DuckDuckGo HTML scraping (free, no API key)
    DuckDuckGo,
    /// Self-hosted SearXNG instance
    SearXNG { url: String },
    /// No search - only use URL patterns
    None,
}

/// Web search engine for finding news sources
pub struct WebSearch {
    client: Client,
    /// Search provider to use
    provider: SearchProvider,
}

impl WebSearch {
    pub fn new() -> Self {
        Self::with_provider(SearchProvider::default())
    }

    /// Create with a specific search provider
    pub fn with_provider(provider: SearchProvider) -> Self {
        Self {
            client: Client::builder()
                .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
                .timeout(Duration::from_secs(15))
                .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
                .build()
                .expect("Failed to create HTTP client"),
            provider,
        }
    }

    /// Create with a self-hosted SearXNG URL
    pub fn with_searxng(url: impl Into<String>) -> Self {
        Self::with_provider(SearchProvider::SearXNG { url: url.into() })
    }

    /// Create with DuckDuckGo search provider
    pub fn with_duckduckgo() -> Self {
        Self::with_provider(SearchProvider::DuckDuckGo)
    }

    /// Search using the configured provider
    pub async fn search_web(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        match &self.provider {
            SearchProvider::VeracityCloud => self.search_veracity_api(query).await,
            SearchProvider::DuckDuckGo => self.search_duckduckgo(query).await,
            SearchProvider::SearXNG { url } => self.search_searxng_instance(url, query).await,
            SearchProvider::None => {
                tracing::debug!("No search provider configured, skipping web search");
                Ok(vec![])
            }
        }
    }

    /// Search Veracity cloud API
    async fn search_veracity_api(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        let search_url = format!(
            "{}?q={}&limit={}",
            VERACITY_SEARCH_API,
            urlencoding::encode(query),
            MAX_SEARCH_RESULTS
        );

        tracing::debug!(url = %search_url, "Searching Veracity API");

        let response = self
            .client
            .get(&search_url)
            .send()
            .await
            .context("Failed to fetch Veracity search results")?;

        let status = response.status();
        if !status.is_success() {
            tracing::warn!(status = %status, "Veracity search API unavailable, falling back to URL patterns");
            return Ok(vec![]);
        }

        self.parse_search_response(response).await
    }

    /// Search a SearXNG instance
    async fn search_searxng_instance(
        &self,
        instance: &str,
        query: &str,
    ) -> Result<Vec<WebSearchResult>> {
        self.search_searxng_with_category(instance, query, "general")
            .await
    }

    /// Search a SearXNG instance with a specific category
    async fn search_searxng_with_category(
        &self,
        instance: &str,
        query: &str,
        category: &str,
    ) -> Result<Vec<WebSearchResult>> {
        let search_url = format!(
            "{}/search?q={}&format=json&categories={}",
            instance.trim_end_matches('/'),
            urlencoding::encode(query),
            category
        );

        tracing::debug!(url = %search_url, category = %category, "Searching SearXNG");

        let response = self
            .client
            .get(&search_url)
            .send()
            .await
            .context("Failed to fetch SearXNG results")?;

        let status = response.status();
        if !status.is_success() {
            anyhow::bail!("SearXNG returned status {}", status);
        }

        self.parse_search_response(response).await
    }

    /// Search SearXNG news category to find news sources covering a topic
    ///
    /// Returns deduplicated news sources (by domain) that publish articles about the query.
    pub async fn search_news_sources_via_category(
        &self,
        query: &str,
    ) -> Result<Vec<WebSearchResult>> {
        let instance = match &self.provider {
            SearchProvider::SearXNG { url } => url.clone(),
            SearchProvider::VeracityCloud => {
                return self.search_news_sources(query).await;
            }
            SearchProvider::DuckDuckGo => {
                return self.search_duckduckgo(query).await;
            }
            SearchProvider::None => return Ok(vec![]),
        };

        let results = self
            .search_searxng_with_category(&instance, query, "news")
            .await?;

        // Extract unique source domains from news article results
        let mut seen_domains = std::collections::HashSet::new();
        let mut sources = Vec::new();

        for result in results {
            if let Ok(url) = url::Url::parse(&result.url) {
                if let Some(domain) = url.domain() {
                    let domain_key = domain.to_lowercase();

                    // Skip if we've already seen this domain
                    if seen_domains.contains(&domain_key) {
                        continue;
                    }
                    seen_domains.insert(domain_key.clone());

                    // Create a source entry (use the domain's root as the source URL)
                    let source_url = format!("{}://{}", url.scheme(), domain);

                    let mut source = WebSearchResult {
                        title: extract_source_name(&domain_key),
                        url: source_url,
                        description: format!("News source covering {}", query),
                        category: SourceCategory::News,
                    };

                    // Use the article title to improve source description if it mentions the source
                    if result.title.contains(" - ") {
                        if let Some(source_name) = result.title.split(" - ").last() {
                            source.title = source_name.trim().to_string();
                        }
                    } else if result.title.contains(" | ") {
                        if let Some(source_name) = result.title.split(" | ").last() {
                            source.title = source_name.trim().to_string();
                        }
                    }

                    sources.push(source);

                    // Limit to reasonable number of sources
                    if sources.len() >= MAX_SEARCH_RESULTS {
                        break;
                    }
                }
            }
        }

        tracing::info!(
            query = %query,
            sources_found = sources.len(),
            "News category search complete"
        );

        Ok(sources)
    }

    /// Parse search API response (works for both Veracity and SearXNG)
    async fn parse_search_response(
        &self,
        response: reqwest::Response,
    ) -> Result<Vec<WebSearchResult>> {
        let api_response: SearchApiResponse = response
            .json()
            .await
            .context("Failed to parse search JSON response")?;

        let results: Vec<WebSearchResult> = api_response
            .results
            .into_iter()
            .take(MAX_SEARCH_RESULTS)
            .map(|r| WebSearchResult {
                title: r.title,
                url: r.url,
                description: r.content.or(r.snippet).unwrap_or_default(),
                category: SourceCategory::default(),
            })
            .collect();

        tracing::debug!(count = results.len(), "Search complete");
        Ok(results)
    }

    /// Search with delay (for consecutive searches)
    pub async fn search_web_with_delay(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        sleep(Duration::from_millis(SEARCH_REQUEST_DELAY_MS)).await;
        self.search_web(query).await
    }

    /// Search for a website by trying common URL patterns
    ///
    /// Instead of using a search engine (which may require CAPTCHA),
    /// we try to construct the URL directly and validate it.
    pub async fn search_source(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        let query_clean = query.trim().to_lowercase();
        let query_slug = query_clean.replace(' ', "");

        // Try common URL patterns
        let candidates = vec![
            format!("https://{}.com", query_slug),
            format!("https://www.{}.com", query_slug),
            format!("https://{}.org", query_slug),
            format!("https://{}.net", query_slug),
            format!("https://{}.in", query_slug), // Indian sites
            format!("https://{}.co.uk", query_slug),
            format!("https://{}.io", query_slug),
        ];

        let mut results = Vec::new();

        for url in candidates {
            if let Ok(result) = self.check_website(&url).await {
                results.push(result);
                // Return on first successful match
                break;
            }
        }

        Ok(results)
    }

    /// Search for news sources and blogs related to a topic
    ///
    /// Uses SearXNG to search for "[query] news RSS" and similar patterns
    /// to find news sources and content sites rather than just the main website.
    pub async fn search_news_sources(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        let mut all_results = Vec::new();
        let mut seen_domains = std::collections::HashSet::new();

        // Search for news sources and RSS feeds about this topic
        let search_queries = vec![
            format!("{} news RSS feed", query),
            format!("{} blog RSS feed", query),
        ];

        for search_query in search_queries {
            // Use SearXNG with delay between requests
            if let Ok(results) = self.search_web_with_delay(&search_query).await {
                for result in results {
                    // Extract domain to avoid duplicates
                    if let Ok(url) = url::Url::parse(&result.url) {
                        if let Some(domain) = url.domain() {
                            let domain_key = domain.to_lowercase();
                            // Skip if we've already seen this domain
                            if seen_domains.contains(&domain_key) {
                                continue;
                            }
                            // Skip main corporate sites for generic searches
                            // (we want blogs, not salesforce.com itself)
                            let query_lower = query.to_lowercase();
                            let is_main_site = domain_key
                                == format!("{}.com", query_lower.replace(' ', ""))
                                || domain_key
                                    == format!("www.{}.com", query_lower.replace(' ', ""));

                            if !is_main_site {
                                seen_domains.insert(domain_key);
                                all_results.push(result);
                            }
                        }
                    }
                }
            }

            // Stop if we have enough results
            if all_results.len() >= MAX_NEWS_SOURCES {
                break;
            }
        }

        // If we found nothing, fall back to direct URL search
        if all_results.is_empty() {
            return self.search_source(query).await;
        }

        all_results.truncate(MAX_SEARCH_RESULTS);
        Ok(all_results)
    }

    /// Alias for backward compatibility
    pub async fn search_blogs(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        self.search_news_sources(query).await
    }

    /// Search and return categorized results
    ///
    /// Groups results into Official, News, Blogs, Community, and Other categories.
    /// Uses SearXNG (privacy-respecting metasearch) with fallback to direct URL patterns.
    /// Runs searches in parallel for speed.
    pub async fn search_categorized(&self, query: &str) -> Result<CategorizedResults> {
        tracing::info!(query = %query, "Starting categorized search (parallel)");

        let mut results = CategorizedResults::default();
        let mut seen_domains = std::collections::HashSet::new();
        let query_lower = query.to_lowercase();
        let query_slug = query_lower.replace([' ', '-'], "");

        // 1. First, try to find the official site via direct URL (fast, local check)
        tracing::debug!("Step 1: Searching for official site");
        if let Ok(official_results) = self.search_source(query).await {
            for mut result in official_results {
                result.category = SourceCategory::Official;
                if let Ok(url) = url::Url::parse(&result.url) {
                    if let Some(domain) = url.domain() {
                        seen_domains.insert(domain.to_lowercase());
                    }
                }
                results.official.push(result);
            }
        }

        // 2. Run all web searches in PARALLEL
        tracing::debug!("Step 2: Running parallel web searches");
        let blog_query = format!("{} blog RSS", query);
        let community_query = format!("{} forum community", query);

        // Use news category for actual news sources, general for blogs/community
        let (news_results, blog_results, community_results) = tokio::join!(
            self.search_news_sources_via_category(query),
            self.search_web(&blog_query),
            self.search_web(&community_query)
        );

        // Process news results - these come from the news category, already verified as news sources
        if let Ok(news_results) = news_results {
            for result in news_results.into_iter().take(MAX_NEWS_SOURCES) {
                if let Ok(url) = url::Url::parse(&result.url) {
                    if let Some(domain) = url.domain() {
                        let domain_key = domain.to_lowercase();
                        if seen_domains.contains(&domain_key) {
                            continue;
                        }
                        seen_domains.insert(domain_key.clone());
                        results.news.push(result);
                    }
                }
            }
        }

        // Process blog results
        if let Ok(blog_results) = blog_results {
            for result in blog_results.into_iter().take(MAX_BLOG_SOURCES) {
                if let Ok(url) = url::Url::parse(&result.url) {
                    if let Some(domain) = url.domain() {
                        let domain_key = domain.to_lowercase();
                        if seen_domains.contains(&domain_key) {
                            continue;
                        }
                        seen_domains.insert(domain_key.clone());

                        let mut result = result;
                        result.category =
                            self.categorize_domain(&domain_key, &result.title, &query_slug);

                        match result.category {
                            SourceCategory::News => results.news.push(result),
                            SourceCategory::Blog => results.blogs.push(result),
                            SourceCategory::Community => results.community.push(result),
                            SourceCategory::Official => results.official.push(result),
                            _ => results.other.push(result),
                        }
                    }
                }
            }
        }

        // Process community results
        if let Ok(community_results) = community_results {
            for result in community_results.into_iter().take(MAX_COMMUNITY_SOURCES) {
                if let Ok(url) = url::Url::parse(&result.url) {
                    if let Some(domain) = url.domain() {
                        let domain_key = domain.to_lowercase();
                        if seen_domains.contains(&domain_key) {
                            continue;
                        }
                        seen_domains.insert(domain_key);

                        let mut result = result;
                        result.category = SourceCategory::Community;
                        results.community.push(result);
                    }
                }
            }
        }

        // 3. Fallback: Try direct URL patterns if we got no results from SearXNG
        if results.news.is_empty() && results.blogs.is_empty() {
            tracing::debug!("Step 3: Fallback to direct URL patterns");
            let blog_patterns = vec![
                format!("https://blog.{}.com", query_slug),
                format!("https://developer.{}.com", query_slug),
            ];

            for url in blog_patterns {
                if let Ok(result) = self.check_website(&url).await {
                    if let Ok(parsed) = url::Url::parse(&result.url) {
                        if let Some(domain) = parsed.domain() {
                            let domain_key = domain.to_lowercase();
                            if !seen_domains.contains(&domain_key) {
                                seen_domains.insert(domain_key.clone());
                                let mut result = result;
                                result.category =
                                    self.categorize_domain(&domain_key, &result.title, &query_slug);
                                results.blogs.push(result);
                            }
                        }
                    }
                }
            }
        }

        tracing::info!(
            official = results.official.len(),
            news = results.news.len(),
            blogs = results.blogs.len(),
            community = results.community.len(),
            other = results.other.len(),
            "Categorized search complete"
        );

        Ok(results)
    }

    /// Categorize a domain based on known patterns
    fn categorize_domain(&self, domain: &str, title: &str, query_slug: &str) -> SourceCategory {
        let domain_lower = domain.to_lowercase();
        let title_lower = title.to_lowercase();

        // Check if it's the official site
        if domain_lower.contains(query_slug)
            || domain_lower == format!("{}.com", query_slug)
            || domain_lower == format!("www.{}.com", query_slug)
        {
            return SourceCategory::Official;
        }

        // Known news domains
        let news_domains = [
            "techcrunch",
            "theverge",
            "wired",
            "arstechnica",
            "zdnet",
            "cnet",
            "reuters",
            "bloomberg",
            "forbes",
            "businessinsider",
            "venturebeat",
            "theregister",
            "infoworld",
            "computerworld",
            "news",
            "times",
            "post",
            "guardian",
            "bbc",
            "cnn",
            "nytimes",
            "wsj",
            "ft.com",
        ];
        if news_domains.iter().any(|n| domain_lower.contains(n)) {
            return SourceCategory::News;
        }

        // Known blog platforms
        let blog_domains = [
            "medium.com",
            "substack.com",
            "wordpress.com",
            "blogger.com",
            "ghost.io",
            "hashnode",
            "dev.to",
            "blog",
        ];
        if blog_domains.iter().any(|b| domain_lower.contains(b)) {
            return SourceCategory::Blog;
        }

        // Known community/forum domains
        let community_domains = [
            "reddit.com",
            "stackoverflow.com",
            "stackexchange",
            "quora.com",
            "discord",
            "slack",
            "community",
            "forum",
            "discuss",
        ];
        if community_domains.iter().any(|c| domain_lower.contains(c)) {
            return SourceCategory::Community;
        }

        // Known documentation domains
        let doc_domains = [
            "docs.",
            "documentation",
            "developer.",
            "developers.",
            "help.",
            "support.",
            "kb.",
            "knowledge",
        ];
        if doc_domains.iter().any(|d| domain_lower.contains(d)) {
            return SourceCategory::Documentation;
        }

        // Check title for hints
        if title_lower.contains("news")
            || title_lower.contains("daily")
            || title_lower.contains("times")
        {
            return SourceCategory::News;
        }
        if title_lower.contains("blog") {
            return SourceCategory::Blog;
        }
        if title_lower.contains("forum") || title_lower.contains("community") {
            return SourceCategory::Community;
        }

        SourceCategory::Other
    }

    /// Check if a website exists and extract its title
    async fn check_website(&self, url: &str) -> Result<WebSearchResult> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .context("Failed to fetch website")?;

        if !response.status().is_success() {
            anyhow::bail!("Website returned status {}", response.status());
        }

        let final_url = response.url().to_string();
        let html = response.text().await.context("Failed to read response")?;

        let document = Html::parse_document(&html);

        // Extract title
        let title_selector = Selector::parse("title").unwrap();
        let title = document
            .select(&title_selector)
            .next()
            .map(|el| el.text().collect::<String>().trim().to_string())
            .unwrap_or_else(|| url.to_string());

        // Extract description from meta tag
        let meta_selector = Selector::parse("meta[name='description']").unwrap();
        let description = document
            .select(&meta_selector)
            .next()
            .and_then(|el| el.value().attr("content"))
            .map(|s| s.to_string())
            .unwrap_or_default();

        Ok(WebSearchResult {
            title,
            url: final_url,
            description,
            category: SourceCategory::default(),
        })
    }

    /// Search using DuckDuckGo
    pub async fn search_duckduckgo(&self, query: &str) -> Result<Vec<WebSearchResult>> {
        let search_url = format!(
            "https://html.duckduckgo.com/html/?q={}",
            urlencoding::encode(query)
        );

        tracing::debug!(url = %search_url, "Searching DuckDuckGo");

        let response = self
            .client
            .get(&search_url)
            .send()
            .await
            .context("Failed to fetch search results")?;

        let status = response.status();
        tracing::debug!(status = %status, "DuckDuckGo response received");

        if !status.is_success() {
            anyhow::bail!("DuckDuckGo returned status {}", status);
        }

        let html = response
            .text()
            .await
            .context("Failed to read search response")?;

        // Check for CAPTCHA or bot detection — DDG uses various phrasings
        if html.contains("bot") || html.contains("anomaly") || html.contains("challenge-form") {
            tracing::warn!("DuckDuckGo bot detection / CAPTCHA triggered");
            anyhow::bail!("DuckDuckGo bot detection - CAPTCHA required. Configure SearXNG instead.");
        }

        let results = self.parse_duckduckgo_results(&html)?;

        if results.is_empty() {
            tracing::warn!(query = %query, "DuckDuckGo returned 0 parseable results");
        }

        tracing::debug!(count = results.len(), query = %query, "DuckDuckGo search results parsed");

        Ok(results)
    }

    fn parse_duckduckgo_results(&self, html: &str) -> Result<Vec<WebSearchResult>> {
        let document = Html::parse_document(html);
        let mut results = Vec::new();

        let result_selector = Selector::parse(".result").unwrap();
        let title_selector = Selector::parse(".result__a").unwrap();
        let snippet_selector = Selector::parse(".result__snippet").unwrap();
        let url_selector = Selector::parse(".result__url").unwrap();

        for result in document.select(&result_selector) {
            let title_elem = result.select(&title_selector).next();
            let snippet_elem = result.select(&snippet_selector).next();
            let url_elem = result.select(&url_selector).next();

            if let Some(title_el) = title_elem {
                let title = title_el.text().collect::<String>().trim().to_string();

                let url = if let Some(href) = title_el.value().attr("href") {
                    self.extract_url_from_ddg_redirect(href)
                        .unwrap_or_else(|| href.to_string())
                } else if let Some(url_el) = url_elem {
                    let url_text = url_el.text().collect::<String>().trim().to_string();
                    if !url_text.starts_with("http") {
                        format!("https://{}", url_text)
                    } else {
                        url_text
                    }
                } else {
                    continue;
                };

                let description = snippet_elem
                    .map(|el| el.text().collect::<String>().trim().to_string())
                    .unwrap_or_default();

                if url.contains("duckduckgo.com") || title.is_empty() {
                    continue;
                }

                results.push(WebSearchResult {
                    title,
                    url,
                    description,
                    category: SourceCategory::default(),
                });
            }
        }

        results.truncate(MAX_SEARCH_RESULTS);
        Ok(results)
    }

    fn extract_url_from_ddg_redirect(&self, redirect_url: &str) -> Option<String> {
        if redirect_url.contains("uddg=") {
            let parts: Vec<&str> = redirect_url.split("uddg=").collect();
            if parts.len() > 1 {
                let encoded = parts[1].split('&').next()?;
                return urlencoding::decode(encoded).ok().map(|s| s.into_owned());
            }
        }
        None
    }
}

/// Extract a readable source name from a domain
fn extract_source_name(domain: &str) -> String {
    // Remove common prefixes
    let domain = domain.strip_prefix("www.").unwrap_or(domain);

    // Remove TLD and capitalize
    let name = domain.split('.').next().unwrap_or(domain);

    // Capitalize first letter
    let mut chars = name.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().chain(chars).collect(),
    }
}

impl Default for WebSearch {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Requires network access"]
    async fn test_search_opindia() {
        let search = WebSearch::new();
        let results = search.search_source("Opindia").await.unwrap();
        assert!(!results.is_empty());
        // Should find opindia.com in results
        assert!(results.iter().any(|r| r.url.contains("opindia")));
    }

    #[tokio::test]
    #[ignore = "Requires network access"]
    async fn test_search_bbc() {
        let search = WebSearch::new();
        let results = search.search_source("BBC News").await.unwrap();
        assert!(!results.is_empty());
        // Should find bbc in results
        assert!(results.iter().any(|r| r.url.contains("bbc")));
    }

    #[test]
    fn test_extract_source_name() {
        assert_eq!(extract_source_name("www.techcrunch.com"), "Techcrunch");
        assert_eq!(extract_source_name("reuters.com"), "Reuters");
        assert_eq!(extract_source_name("bbc.co.uk"), "Bbc");
    }

    #[tokio::test]
    #[ignore = "Requires SearXNG instance"]
    async fn test_search_news_sources_via_category() {
        let search = WebSearch::with_searxng("http://localhost:8888");
        let results = search
            .search_news_sources_via_category("Salesforce")
            .await
            .unwrap();

        // Should return news sources, not random pages
        for result in &results {
            assert_eq!(result.category, SourceCategory::News);
            // URL should be a domain root, not an article URL
            let url = url::Url::parse(&result.url).unwrap();
            assert!(url.path() == "/" || url.path().is_empty());
        }
    }
}
