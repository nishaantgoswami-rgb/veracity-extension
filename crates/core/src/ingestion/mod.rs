//! # Ingestion Module
//!
//! Ports and adapters for fetching content from external sources.
//!
//! ## Ports (Traits)
//! - [`FeedFetcher`]: Fetches and parses RSS/Atom feeds
//! - [`ContentScraper`]: Scrapes and extracts readable content from URLs
//!
//! ## Adapters (Implementations)
//! - [`RssFeedFetcher`]: Default implementation using `feed-rs`
//! - [`WebScrapeFetcher`]: Article discovery via HTML scraping (for sites without RSS)
//! - [`WebContentScraper`]: Default implementation using `reqwest` + `readability`

mod content_scraper;
mod feed_fetcher;
mod traits;
mod types;
mod web_scrape_fetcher;

pub use content_scraper::WebContentScraper;
pub use feed_fetcher::RssFeedFetcher;
pub use traits::{ContentScraper, FeedFetcher};
pub use types::{FeedItem, FeedMetadata, ScrapedContent};
pub use web_scrape_fetcher::WebScrapeFetcher;
