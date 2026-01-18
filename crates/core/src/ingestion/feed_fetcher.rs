//! RSS/Atom feed fetcher implementation using `feed-rs`.

use async_trait::async_trait;
use feed_rs::parser;
use reqwest::Client;
use url::Url;

use super::traits::FeedFetcher;
use super::types::FeedItem;
use crate::{CoreError, CoreResult};

/// Default feed fetcher using `feed-rs` for parsing.
pub struct RssFeedFetcher {
    client: Client,
}

impl RssFeedFetcher {
    /// Create a new feed fetcher with default settings.
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent("Veracity/0.1 (News Analysis; +https://github.com/veracity)")
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .expect("Failed to create HTTP client");

        Self { client }
    }

    /// Create a feed fetcher with a custom HTTP client.
    pub fn with_client(client: Client) -> Self {
        Self { client }
    }
}

impl Default for RssFeedFetcher {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl FeedFetcher for RssFeedFetcher {
    async fn fetch_feed(&self, url: &Url) -> CoreResult<Vec<FeedItem>> {
        // Fetch the feed content
        let response = self
            .client
            .get(url.as_str())
            .send()
            .await
            .map_err(|e| CoreError::FeedFetch(e.to_string()))?;

        let bytes = response
            .bytes()
            .await
            .map_err(|e| CoreError::FeedFetch(e.to_string()))?;

        // Parse the feed
        let feed = parser::parse(&bytes[..]).map_err(|e| CoreError::FeedParse(e.to_string()))?;

        // Convert to our FeedItem type
        let items = feed
            .entries
            .into_iter()
            .filter_map(|entry| {
                // Require at least a link to create a FeedItem
                let link = entry.links.first()?.href.clone();
                let link_url = Url::parse(&link).ok()?;

                let mut item = FeedItem::new(
                    entry.id,
                    entry.title.map(|t| t.content).unwrap_or_default(),
                    link_url,
                    url.clone(),
                );

                // Optional fields
                item.published = entry.published.or(entry.updated);
                item.summary = entry.summary.map(|s| s.content);
                item.authors = entry.authors.into_iter().map(|a| a.name).collect();
                item.categories = entry.categories.into_iter().map(|c| c.term).collect();

                // Try to extract image URL from media content or enclosures
                item.image_url = entry
                    .media
                    .iter()
                    .flat_map(|m| m.content.iter())
                    .filter(|c| {
                        c.content_type
                            .as_ref()
                            .map(|t| t.to_string().starts_with("image/"))
                            .unwrap_or(false)
                    })
                    .filter_map(|c| c.url.as_ref().map(|u| u.to_string()))
                    .next()
                    .or_else(|| {
                        // Try enclosures (common in podcasts and some RSS feeds)
                        entry
                            .links
                            .iter()
                            .filter(|l| l.rel.as_deref() == Some("enclosure"))
                            .filter(|l| {
                                l.media_type
                                    .as_ref()
                                    .map(|t| t.to_string().starts_with("image/"))
                                    .unwrap_or(false)
                            })
                            .map(|l| l.href.clone())
                            .next()
                    })
                    .or_else(|| {
                        // Try media thumbnails
                        entry
                            .media
                            .iter()
                            .flat_map(|m| m.thumbnails.iter())
                            .map(|t| t.image.uri.clone())
                            .next()
                    });

                Some(item)
            })
            .collect();

        Ok(items)
    }

    async fn fetch_feeds(&self, urls: &[Url]) -> Vec<CoreResult<Vec<FeedItem>>> {
        // Fetch all feeds concurrently using tokio
        let futures: Vec<_> = urls.iter().map(|url| self.fetch_feed(url)).collect();

        futures::future::join_all(futures).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feed_fetcher_creation() {
        let fetcher = RssFeedFetcher::new();
        // Just verify it doesn't panic
        drop(fetcher);
    }

    #[test]
    fn test_default_impl() {
        let fetcher = RssFeedFetcher::default();
        drop(fetcher);
    }
}
