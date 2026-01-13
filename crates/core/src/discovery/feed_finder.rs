//! Auto-discover RSS/Atom feeds from website URLs

use anyhow::{Context, Result};
use reqwest::Client;
use scraper::{Html, Selector};
use url::Url;

/// Discovered feed information
#[derive(Debug, Clone)]
pub struct DiscoveredFeed {
    /// Feed URL
    pub url: String,
    /// Feed title (if found)
    pub title: Option<String>,
    /// Feed type (rss, atom, etc.)
    pub feed_type: String,
}

/// Discovers RSS/Atom feeds from websites
pub struct FeedFinder {
    client: Client,
}

impl FeedFinder {
    pub fn new() -> Self {
        Self {
            client: Client::builder()
                .user_agent("Veracity/1.0 (Feed Discovery)")
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .expect("Failed to create HTTP client"),
        }
    }

    /// Discover feeds from a website URL
    ///
    /// Tries multiple strategies:
    /// 1. Check for <link rel="alternate"> tags in HTML
    /// 2. Try common feed URL patterns (/feed, /rss, /atom.xml, etc.)
    pub async fn discover(&self, website_url: &str) -> Result<Vec<DiscoveredFeed>> {
        let base_url = Url::parse(website_url).context("Invalid URL")?;
        let mut feeds = Vec::new();

        // Strategy 1: Parse HTML for feed links
        if let Ok(html_feeds) = self.find_in_html(&base_url).await {
            feeds.extend(html_feeds);
        }

        // Strategy 2: Try common patterns (only if no feeds found in HTML)
        if feeds.is_empty() {
            if let Ok(pattern_feeds) = self.try_common_patterns(&base_url).await {
                feeds.extend(pattern_feeds);
            }
        }

        // Deduplicate by URL
        feeds.sort_by(|a, b| a.url.cmp(&b.url));
        feeds.dedup_by(|a, b| a.url == b.url);

        Ok(feeds)
    }

    /// Find feed links in HTML <link> tags
    async fn find_in_html(&self, url: &Url) -> Result<Vec<DiscoveredFeed>> {
        let response = self.client.get(url.as_str()).send().await?;
        let html = response.text().await?;
        let document = Html::parse_document(&html);

        let link_selector = Selector::parse("link[rel='alternate']").unwrap();
        let mut feeds = Vec::new();

        for element in document.select(&link_selector) {
            let feed_type = element.value().attr("type").unwrap_or("");

            // Check if it's a feed type
            if feed_type.contains("rss") || feed_type.contains("atom") || feed_type.contains("xml")
            {
                if let Some(href) = element.value().attr("href") {
                    let feed_url = url
                        .join(href)
                        .map(|u| u.to_string())
                        .unwrap_or_else(|_| href.to_string());
                    let title = element.value().attr("title").map(String::from);

                    feeds.push(DiscoveredFeed {
                        url: feed_url,
                        title,
                        feed_type: Self::normalize_feed_type(feed_type),
                    });
                }
            }
        }

        Ok(feeds)
    }

    /// Try common feed URL patterns
    async fn try_common_patterns(&self, base_url: &Url) -> Result<Vec<DiscoveredFeed>> {
        let patterns = [
            "/feed",
            "/feed/",
            "/rss",
            "/rss/",
            "/rss.xml",
            "/atom.xml",
            "/feed.xml",
            "/index.xml",
            "/feeds/posts/default", // Blogger
            "/?feed=rss2",          // WordPress
        ];

        let mut feeds = Vec::new();

        for pattern in patterns {
            let feed_url = match base_url.join(pattern) {
                Ok(u) => u,
                Err(_) => continue,
            };

            // Quick HEAD request to check if it exists
            if let Ok(response) = self.client.head(feed_url.as_str()).send().await {
                if response.status().is_success() {
                    // Verify it's actually a feed by checking content type or fetching
                    if let Some(content_type) = response.headers().get("content-type") {
                        let ct = content_type.to_str().unwrap_or("");
                        if ct.contains("xml") || ct.contains("rss") || ct.contains("atom") {
                            feeds.push(DiscoveredFeed {
                                url: feed_url.to_string(),
                                title: None,
                                feed_type: "rss".into(),
                            });
                        }
                    }
                }
            }
        }

        Ok(feeds)
    }

    fn normalize_feed_type(mime_type: &str) -> String {
        if mime_type.contains("atom") {
            "atom".into()
        } else if mime_type.contains("rss") {
            "rss".into()
        } else {
            "xml".into()
        }
    }
}

impl Default for FeedFinder {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Requires network access"]
    async fn test_discover_bbc() {
        let finder = FeedFinder::new();
        let feeds = finder.discover("https://www.bbc.com/news").await.unwrap();
        assert!(!feeds.is_empty());
    }

    #[tokio::test]
    #[ignore = "Requires network access"]
    async fn test_discover_nyt() {
        let finder = FeedFinder::new();
        let feeds = finder.discover("https://www.nytimes.com").await.unwrap();
        assert!(!feeds.is_empty());
    }
}
