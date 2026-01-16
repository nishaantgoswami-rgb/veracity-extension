//! Feed discovery module - find and subscribe to news sources
//!
//! Provides search, categorization, and auto-discovery of RSS/Atom feeds.

mod catalog;
mod feed_finder;
mod web_search;

pub use catalog::{CatalogEntry, Category, FeedCatalog};
pub use feed_finder::{DiscoveredFeed, FeedFinder};
pub use web_search::{CategorizedResults, SourceCategory, WebSearch, WebSearchResult};
