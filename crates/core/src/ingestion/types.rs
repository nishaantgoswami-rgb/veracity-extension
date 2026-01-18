//! Data types for the ingestion module.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

/// Metadata about a feed source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedMetadata {
    /// Unique identifier for this feed
    pub id: Uuid,
    /// The feed URL
    pub url: Url,
    /// Human-readable title of the feed
    pub title: String,
    /// Optional description
    pub description: Option<String>,
    /// Last time this feed was fetched
    pub last_fetched: Option<DateTime<Utc>>,
}

/// A single item from an RSS/Atom feed
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeedItem {
    /// Unique identifier (from feed or generated)
    pub id: String,
    /// Article title
    pub title: String,
    /// URL to the full article
    pub link: Url,
    /// Publication date
    pub published: Option<DateTime<Utc>>,
    /// Brief summary or description from feed
    pub summary: Option<String>,
    /// Author name(s)
    pub authors: Vec<String>,
    /// Categories/tags from feed
    pub categories: Vec<String>,
    /// Source feed URL
    pub source_feed: Url,
    /// Image/thumbnail URL (from media:content, enclosure, or og:image)
    pub image_url: Option<String>,
}

impl FeedItem {
    /// Create a new FeedItem with required fields
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        link: Url,
        source_feed: Url,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            link,
            published: None,
            summary: None,
            authors: Vec::new(),
            categories: Vec::new(),
            source_feed,
            image_url: None,
        }
    }
}

/// Extracted content from a scraped web page
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScrapedContent {
    /// Original URL
    pub url: Url,
    /// Extracted title
    pub title: String,
    /// Main article text (cleaned of boilerplate)
    pub text: String,
    /// HTML content (if preserved)
    pub html: Option<String>,
    /// Byline/author if detected
    pub byline: Option<String>,
    /// Detected publication date
    pub published: Option<DateTime<Utc>>,
    /// Excerpt/lead paragraph
    pub excerpt: Option<String>,
    /// URLs found within the content (for provenance tracking)
    pub links: Vec<Url>,
    /// Time when content was scraped
    pub scraped_at: DateTime<Utc>,
    /// Word count of extracted text
    pub word_count: usize,
}

impl ScrapedContent {
    /// Create a new ScrapedContent with required fields
    pub fn new(url: Url, title: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        let word_count = text.split_whitespace().count();

        Self {
            url,
            title: title.into(),
            text,
            html: None,
            byline: None,
            published: None,
            excerpt: None,
            links: Vec::new(),
            scraped_at: Utc::now(),
            word_count,
        }
    }

    /// Check if content appears to be substantive (not just a stub)
    pub fn is_substantive(&self) -> bool {
        self.word_count >= 100
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_feed_item_new() {
        let link = Url::parse("https://example.com/article").unwrap();
        let source = Url::parse("https://example.com/feed.xml").unwrap();

        let item = FeedItem::new("123", "Test Article", link.clone(), source);

        assert_eq!(item.id, "123");
        assert_eq!(item.title, "Test Article");
        assert_eq!(item.link, link);
        assert!(item.authors.is_empty());
    }

    #[test]
    fn test_scraped_content_word_count() {
        let url = Url::parse("https://example.com").unwrap();
        let content = ScrapedContent::new(url, "Title", "This is a test with seven words");

        assert_eq!(content.word_count, 7);
        assert!(!content.is_substantive());
    }

    #[test]
    fn test_scraped_content_substantive() {
        let url = Url::parse("https://example.com").unwrap();
        let long_text = "word ".repeat(150);
        let content = ScrapedContent::new(url, "Title", long_text);

        assert!(content.is_substantive());
    }
}
