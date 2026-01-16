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
                .timeout(std::time::Duration::from_secs(3)) // Fast timeout - we're doing many requests
                .connect_timeout(std::time::Duration::from_secs(2))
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

        // Sort to prioritize main feeds over comments/specialized feeds
        Self::prioritize_main_feeds(&mut feeds);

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

    /// Try common feed URL patterns - runs in PARALLEL for speed
    async fn try_common_patterns(&self, base_url: &Url) -> Result<Vec<DiscoveredFeed>> {
        // Only check the most common patterns to keep it fast
        let patterns = ["/feed", "/rss", "/atom.xml", "/feed.xml"];

        // Build all URLs first
        let urls: Vec<_> = patterns
            .iter()
            .filter_map(|pattern| base_url.join(pattern).ok())
            .collect();

        // Check all patterns in PARALLEL
        let futures: Vec<_> = urls
            .into_iter()
            .map(|feed_url| {
                let client = self.client.clone();
                async move {
                    match client.head(feed_url.as_str()).send().await {
                        Ok(response) if response.status().is_success() => {
                            if let Some(content_type) = response.headers().get("content-type") {
                                let ct = content_type.to_str().unwrap_or("");
                                if ct.contains("xml") || ct.contains("rss") || ct.contains("atom") {
                                    return Some(DiscoveredFeed {
                                        url: feed_url.to_string(),
                                        title: None,
                                        feed_type: "rss".into(),
                                    });
                                }
                            }
                            None
                        }
                        _ => None,
                    }
                }
            })
            .collect();

        let results = futures::future::join_all(futures).await;
        Ok(results.into_iter().flatten().collect())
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

    /// Prioritize main content feeds over comments, embeds, and specialized feeds
    fn prioritize_main_feeds(feeds: &mut Vec<DiscoveredFeed>) {
        feeds.sort_by(|a, b| {
            let score_a = Self::feed_priority_score(&a.url, a.title.as_deref());
            let score_b = Self::feed_priority_score(&b.url, b.title.as_deref());
            score_b.cmp(&score_a) // Higher score = higher priority
        });
    }

    /// Score a feed URL to prioritize main feeds
    /// Higher score = more likely to be the main content feed
    fn feed_priority_score(url: &str, title: Option<&str>) -> i32 {
        let url_lower = url.to_lowercase();
        let title_lower = title.map(|t| t.to_lowercase()).unwrap_or_default();

        let mut score = 0;

        // Penalize comments feeds
        if url_lower.contains("comment") || title_lower.contains("comment") {
            score -= 100;
        }

        // Penalize oEmbed and other specialized formats
        if url_lower.contains("oembed") || url_lower.contains("embed") {
            score -= 100;
        }

        // Penalize podcasts if we're looking for news
        if url_lower.contains("podcast") {
            score -= 50;
        }

        // Bonus for simple /feed or /rss paths (main feed)
        if url_lower.ends_with("/feed") || url_lower.ends_with("/feed/") {
            score += 50;
        }
        if url_lower.ends_with("/rss") || url_lower.ends_with("/rss/") {
            score += 50;
        }
        if url_lower.ends_with("/atom.xml") || url_lower.ends_with("/atom") {
            score += 50;
        }

        // Prefer RSS over Atom (RSS is more common for news)
        if url_lower.contains("rss") {
            score += 10;
        }

        score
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

    #[tokio::test]
    #[ignore = "Requires network access"]
    async fn test_discover_opindia() {
        let finder = FeedFinder::new();
        let feeds = finder.discover("https://www.opindia.com").await.unwrap();
        println!("OpIndia feeds found: {:?}", feeds);
        assert!(!feeds.is_empty(), "Should find OpIndia RSS feed");
        assert!(
            feeds.iter().any(|f| f.url.contains("feed")),
            "Should contain /feed URL"
        );
    }
}
