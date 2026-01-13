//! Feed discovery module - find and subscribe to news sources
//!
//! Provides search, categorization, and auto-discovery of RSS/Atom feeds.

mod catalog;
mod feed_finder;

pub use catalog::{CatalogEntry, Category, FeedCatalog};
pub use feed_finder::FeedFinder;
