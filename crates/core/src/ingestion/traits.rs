//! Port definitions (traits) for the ingestion module.
//!
//! These traits define the interfaces that adapters must implement.
//! The core business logic depends only on these traits, not concrete implementations.

use async_trait::async_trait;
use url::Url;

use super::types::{FeedItem, ScrapedContent};
use crate::CoreResult;

/// Port for fetching and parsing RSS/Atom feeds.
///
/// Implementations should handle:
/// - HTTP fetching with appropriate timeouts
/// - Feed format detection (RSS 1.0, RSS 2.0, Atom)
/// - Error recovery for malformed feeds
///
/// # Example
///
/// ```ignore
/// let fetcher = RssFeedFetcher::new();
/// let items = fetcher.fetch_feed(&feed_url).await?;
/// for item in items {
///     println!("Article: {}", item.title);
/// }
/// ```
#[async_trait]
pub trait FeedFetcher: Send + Sync {
    /// Fetch and parse a feed, returning all items.
    ///
    /// # Arguments
    /// * `url` - The feed URL (RSS or Atom)
    ///
    /// # Returns
    /// A vector of parsed feed items, or an error if fetching/parsing fails.
    async fn fetch_feed(&self, url: &Url) -> CoreResult<Vec<FeedItem>>;

    /// Fetch multiple feeds concurrently.
    ///
    /// # Arguments
    /// * `urls` - Slice of feed URLs to fetch
    ///
    /// # Returns
    /// A vector of results, one per input URL (preserving order).
    async fn fetch_feeds(&self, urls: &[Url]) -> Vec<CoreResult<Vec<FeedItem>>> {
        // Default implementation fetches sequentially
        // Implementations can override for concurrent fetching
        let mut results = Vec::with_capacity(urls.len());
        for url in urls {
            results.push(self.fetch_feed(url).await);
        }
        results
    }
}

/// Port for scraping and extracting readable content from web pages.
///
/// Implementations should:
/// - Fetch HTML content with appropriate User-Agent
/// - Extract main article content (removing nav, ads, etc.)
/// - Parse and extract embedded links for provenance tracking
/// - Handle common anti-scraping measures gracefully
///
/// # Example
///
/// ```ignore
/// let scraper = WebContentScraper::new();
/// let content = scraper.scrape(&article_url).await?;
/// println!("Article text: {}", content.text);
/// println!("Found {} links", content.links.len());
/// ```
#[async_trait]
pub trait ContentScraper: Send + Sync {
    /// Scrape a URL and extract readable content.
    ///
    /// # Arguments
    /// * `url` - The page URL to scrape
    ///
    /// # Returns
    /// Extracted content including text, metadata, and embedded links.
    async fn scrape(&self, url: &Url) -> CoreResult<ScrapedContent>;

    /// Scrape multiple URLs concurrently.
    ///
    /// # Arguments
    /// * `urls` - Slice of URLs to scrape
    ///
    /// # Returns
    /// A vector of results, one per input URL (preserving order).
    async fn scrape_many(&self, urls: &[Url]) -> Vec<CoreResult<ScrapedContent>> {
        // Default implementation scrapes sequentially
        // Implementations can override for concurrent scraping
        let mut results = Vec::with_capacity(urls.len());
        for url in urls {
            results.push(self.scrape(url).await);
        }
        results
    }

    /// Check if a URL is likely scrapeable (not blocked, valid scheme, etc.)
    ///
    /// # Arguments
    /// * `url` - The URL to check
    ///
    /// # Returns
    /// `true` if the URL appears scrapeable, `false` otherwise.
    fn is_scrapeable(&self, url: &Url) -> bool {
        matches!(url.scheme(), "http" | "https")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Mock implementation for testing trait bounds
    struct MockFetcher;

    #[async_trait]
    impl FeedFetcher for MockFetcher {
        async fn fetch_feed(&self, _url: &Url) -> CoreResult<Vec<FeedItem>> {
            Ok(vec![])
        }
    }

    struct MockScraper;

    #[async_trait]
    impl ContentScraper for MockScraper {
        async fn scrape(&self, url: &Url) -> CoreResult<ScrapedContent> {
            Ok(ScrapedContent::new(url.clone(), "Mock", "Mock content"))
        }
    }

    #[test]
    fn test_scraper_is_scrapeable() {
        let scraper = MockScraper;

        let https_url = Url::parse("https://example.com").unwrap();
        let http_url = Url::parse("http://example.com").unwrap();
        let ftp_url = Url::parse("ftp://example.com").unwrap();

        assert!(scraper.is_scrapeable(&https_url));
        assert!(scraper.is_scrapeable(&http_url));
        assert!(!scraper.is_scrapeable(&ftp_url));
    }
}
