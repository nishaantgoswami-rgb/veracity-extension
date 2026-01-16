//! Web scrape fetcher for sites without RSS feeds.
//!
//! This module provides article discovery by scraping website homepages
//! and news sections to find article links.

use async_trait::async_trait;
use chrono::Utc;
use reqwest::Client;
use scraper::{Html, Selector};
use url::Url;
use uuid::Uuid;

use super::traits::FeedFetcher;
use super::types::FeedItem;
use crate::{CoreError, CoreResult};

/// Fetcher that discovers articles by scraping website HTML.
///
/// Unlike RSS feeds, this fetcher:
/// - Parses the homepage HTML to find article links
/// - Uses heuristics to identify article URLs vs. navigation/footer links
/// - Extracts titles from link text or page scraping
pub struct WebScrapeFetcher {
    client: Client,
}

impl WebScrapeFetcher {
    /// Create a new web scrape fetcher with default settings.
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:128.0) Gecko/20100101 Firefox/128.0")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");

        Self { client }
    }

    /// Create a web scrape fetcher with a custom HTTP client.
    pub fn with_client(client: Client) -> Self {
        Self { client }
    }

    /// Extract article links from HTML content.
    ///
    /// Uses heuristics to identify likely article links:
    /// - Links in article/main content areas
    /// - Links with article-like URL patterns
    /// - Links with substantial title text
    fn extract_article_links(html: &str, base_url: &Url) -> Vec<(Url, String)> {
        let document = Html::parse_document(html);

        // Selectors for common article link patterns
        let article_selectors = [
            // News site patterns
            "article a[href]",
            "main a[href]",
            ".article a[href]",
            ".post a[href]",
            ".story a[href]",
            ".news-item a[href]",
            ".headline a[href]",
            // List patterns
            ".article-list a[href]",
            ".news-list a[href]",
            ".post-list a[href]",
            // Card patterns
            ".card a[href]",
            ".card-title a[href]",
            // Heading patterns (often article titles)
            "h1 a[href]",
            "h2 a[href]",
            "h3 a[href]",
            // Generic content area
            "#content a[href]",
            ".content a[href]",
        ];

        let mut links: Vec<(Url, String)> = Vec::new();
        let mut seen_urls: std::collections::HashSet<String> = std::collections::HashSet::new();

        for selector_str in article_selectors {
            if let Ok(selector) = Selector::parse(selector_str) {
                for element in document.select(&selector) {
                    if let Some(href) = element.value().attr("href") {
                        // Resolve relative URLs
                        if let Ok(url) = base_url.join(href) {
                            // Skip non-HTTP(S) links
                            if !matches!(url.scheme(), "http" | "https") {
                                continue;
                            }

                            // Skip if already seen
                            let url_str = url.to_string();
                            if seen_urls.contains(&url_str) {
                                continue;
                            }

                            // Get link text as title
                            let title: String = element.text().collect::<Vec<_>>().join(" ");
                            let title = title.trim().to_string();

                            // Skip links with very short or empty titles
                            if title.len() < 10 {
                                continue;
                            }

                            // Skip common non-article patterns
                            if Self::is_non_article_url(&url) {
                                continue;
                            }

                            seen_urls.insert(url_str);
                            links.push((url, title));
                        }
                    }
                }
            }
        }

        // If structured selectors found nothing, fall back to broader search
        if links.is_empty() {
            links = Self::fallback_link_extraction(html, base_url);
        }

        // Limit to reasonable number
        links.truncate(50);
        links
    }

    /// Fallback extraction when structured selectors fail.
    /// Looks for any links that appear to be articles based on URL patterns.
    fn fallback_link_extraction(html: &str, base_url: &Url) -> Vec<(Url, String)> {
        let document = Html::parse_document(html);
        let selector = Selector::parse("a[href]").unwrap();

        let mut links: Vec<(Url, String)> = Vec::new();
        let mut seen_urls: std::collections::HashSet<String> = std::collections::HashSet::new();

        for element in document.select(&selector) {
            if let Some(href) = element.value().attr("href") {
                if let Ok(url) = base_url.join(href) {
                    if !matches!(url.scheme(), "http" | "https") {
                        continue;
                    }

                    let url_str = url.to_string();
                    if seen_urls.contains(&url_str) {
                        continue;
                    }

                    // Must look like an article URL
                    if !Self::looks_like_article_url(&url) {
                        continue;
                    }

                    // Must be on same domain (or subdomain)
                    if !Self::is_same_site(&url, base_url) {
                        continue;
                    }

                    let title: String = element.text().collect::<Vec<_>>().join(" ");
                    let title = title.trim().to_string();

                    // Need some title text
                    if title.len() < 10 {
                        continue;
                    }

                    seen_urls.insert(url_str);
                    links.push((url, title));
                }
            }
        }

        links
    }

    /// Check if URL looks like an article (has date/slug patterns).
    fn looks_like_article_url(url: &Url) -> bool {
        let path = url.path().to_lowercase();

        // Check for date-based URL patterns like /2024/01/ or /2024-01-15
        if Self::has_date_pattern(&path) {
            return true;
        }

        // Common article URL patterns (simple string matching)
        let article_patterns = [
            "/article/",
            "/post/",
            "/news/",
            "/story/",
            "/blog/",
            "/p/",
            "/archives/",
            "/entry/",
        ];

        for pattern in article_patterns {
            if path.contains(pattern) {
                return true;
            }
        }

        // Check for slug-like paths (words separated by hyphens)
        let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        if let Some(last) = segments.last() {
            // Looks like a slug if it has multiple hyphen-separated words
            let parts: Vec<&str> = last.split('-').collect();
            if parts.len() >= 3 && last.len() > 20 {
                return true;
            }
        }

        false
    }

    /// Check if path contains date patterns like /2024/01/ or /2024-01-15
    fn has_date_pattern(path: &str) -> bool {
        // Check for /YYYY/MM/ pattern
        let segments: Vec<&str> = path.split('/').collect();
        for window in segments.windows(2) {
            if let [year, month] = window {
                if year.len() == 4
                    && month.len() == 2
                    && year.chars().all(|c| c.is_ascii_digit())
                    && month.chars().all(|c| c.is_ascii_digit())
                {
                    if let (Ok(y), Ok(m)) = (year.parse::<u32>(), month.parse::<u32>()) {
                        if (1990..=2100).contains(&y) && (1..=12).contains(&m) {
                            return true;
                        }
                    }
                }
            }
        }

        // Check for YYYY-MM-DD pattern in any segment
        for segment in &segments {
            if segment.len() == 10
                && segment.chars().nth(4) == Some('-')
                && segment.chars().nth(7) == Some('-')
            {
                let parts: Vec<&str> = segment.split('-').collect();
                if parts.len() == 3 && parts.iter().all(|p| p.chars().all(|c| c.is_ascii_digit())) {
                    return true;
                }
            }
        }

        false
    }

    /// Check if URL is likely NOT an article.
    fn is_non_article_url(url: &Url) -> bool {
        let path = url.path().to_lowercase();

        let non_article_patterns = [
            "/tag/",
            "/tags/",
            "/category/",
            "/categories/",
            "/author/",
            "/about",
            "/contact",
            "/privacy",
            "/terms",
            "/login",
            "/signup",
            "/register",
            "/subscribe",
            "/search",
            "/feed",
            "/rss",
            ".xml",
            ".json",
            ".pdf",
            ".jpg",
            ".png",
            ".gif",
            "/cdn-cgi/",
        ];

        for pattern in non_article_patterns {
            if path.contains(pattern) {
                return true;
            }
        }

        // Skip homepage
        if path == "/" || path.is_empty() {
            return true;
        }

        false
    }

    /// Check if two URLs are on the same site (including subdomains).
    fn is_same_site(url: &Url, base_url: &Url) -> bool {
        let url_host = url.host_str().unwrap_or("");
        let base_host = base_url.host_str().unwrap_or("");

        // Extract root domain (last two parts)
        fn root_domain(host: &str) -> &str {
            let parts: Vec<&str> = host.split('.').collect();
            if parts.len() >= 2 {
                let start = parts.len() - 2;
                // Handle co.uk, com.au etc. (simplified)
                if parts.len() >= 3
                    && (parts[parts.len() - 2] == "co" || parts[parts.len() - 2] == "com")
                {
                    if parts.len() >= 3 {
                        return &host[host.len() - parts[parts.len() - 3..].join(".").len()..];
                    }
                }
                &host[host.len() - parts[start..].join(".").len()..]
            } else {
                host
            }
        }

        root_domain(url_host) == root_domain(base_host)
    }
}

impl Default for WebScrapeFetcher {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl FeedFetcher for WebScrapeFetcher {
    async fn fetch_feed(&self, url: &Url) -> CoreResult<Vec<FeedItem>> {
        // Fetch the page
        let response = self.client.get(url.as_str()).send().await?; // Uses #[from] for reqwest::Error

        if !response.status().is_success() {
            return Err(CoreError::FeedFetch(format!(
                "HTTP {} for {}",
                response.status(),
                url
            )));
        }

        let html = response.text().await?; // Uses #[from] for reqwest::Error

        // Extract article links
        let links = Self::extract_article_links(&html, url);

        // Convert to FeedItems
        let items: Vec<FeedItem> = links
            .into_iter()
            .map(|(link, title)| {
                let mut item = FeedItem::new(
                    Uuid::new_v4().to_string(),
                    title,
                    link,
                    url.clone(), // source is the website URL
                );
                // Set published to now since we don't know actual date
                item.published = Some(Utc::now());
                item
            })
            .collect();

        Ok(items)
    }

    async fn fetch_feeds(&self, urls: &[Url]) -> Vec<CoreResult<Vec<FeedItem>>> {
        let futures: Vec<_> = urls.iter().map(|url| self.fetch_feed(url)).collect();
        futures::future::join_all(futures).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fetcher_creation() {
        let fetcher = WebScrapeFetcher::new();
        drop(fetcher);
    }

    #[test]
    fn test_looks_like_article_url() {
        // Should match
        assert!(WebScrapeFetcher::looks_like_article_url(
            &Url::parse("https://example.com/2024/01/my-article").unwrap()
        ));
        assert!(WebScrapeFetcher::looks_like_article_url(
            &Url::parse("https://example.com/news/breaking-story-about-something").unwrap()
        ));
        assert!(WebScrapeFetcher::looks_like_article_url(
            &Url::parse("https://example.com/blog/this-is-a-long-slug-title").unwrap()
        ));

        // Should not match
        assert!(!WebScrapeFetcher::looks_like_article_url(
            &Url::parse("https://example.com/about").unwrap()
        ));
        assert!(!WebScrapeFetcher::looks_like_article_url(
            &Url::parse("https://example.com/").unwrap()
        ));
    }

    #[test]
    fn test_is_non_article_url() {
        assert!(WebScrapeFetcher::is_non_article_url(
            &Url::parse("https://example.com/tag/news").unwrap()
        ));
        assert!(WebScrapeFetcher::is_non_article_url(
            &Url::parse("https://example.com/about").unwrap()
        ));
        assert!(WebScrapeFetcher::is_non_article_url(
            &Url::parse("https://example.com/feed.xml").unwrap()
        ));

        assert!(!WebScrapeFetcher::is_non_article_url(
            &Url::parse("https://example.com/2024/01/article").unwrap()
        ));
    }

    #[test]
    fn test_is_same_site() {
        let base = Url::parse("https://example.com").unwrap();

        assert!(WebScrapeFetcher::is_same_site(
            &Url::parse("https://example.com/article").unwrap(),
            &base
        ));
        assert!(WebScrapeFetcher::is_same_site(
            &Url::parse("https://www.example.com/article").unwrap(),
            &base
        ));
        assert!(WebScrapeFetcher::is_same_site(
            &Url::parse("https://blog.example.com/article").unwrap(),
            &base
        ));

        assert!(!WebScrapeFetcher::is_same_site(
            &Url::parse("https://other.com/article").unwrap(),
            &base
        ));
    }

    #[test]
    fn test_extract_article_links() {
        let html = r#"
            <html>
                <body>
                    <main>
                        <article>
                            <h2><a href="/2024/01/breaking-news-story">Breaking News: Something Important Happened</a></h2>
                        </article>
                        <article>
                            <h2><a href="/news/another-story-here">Another Story About Current Events</a></h2>
                        </article>
                        <a href="/about">About</a>
                        <a href="/tag/news">News Tag</a>
                    </main>
                </body>
            </html>
        "#;

        let base_url = Url::parse("https://example.com").unwrap();
        let links = WebScrapeFetcher::extract_article_links(html, &base_url);

        assert_eq!(links.len(), 2);
        assert!(links.iter().any(|(_, title)| title.contains("Breaking")));
        assert!(links.iter().any(|(_, title)| title.contains("Another")));
    }
}
