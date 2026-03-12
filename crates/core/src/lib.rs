//! # Veracity Core
//!
//! The shared business logic crate for Veracity - an AI-powered forensic news analysis platform.
//!
//! This crate implements a hexagonal (ports & adapters) architecture where:
//! - **Ports** are defined as traits in each module
//! - **Adapters** are concrete implementations that can be swapped
//!
//! ## Modules
//!
//! - [`ingestion`]: Content fetching from RSS feeds and web pages
//! - [`analysis`]: The "Truth Engine" - de-fluffing and fact extraction
//! - [`media`]: Video/image forensics and timeline detection
//! - [`provenance`]: Source chain tracking and credibility scoring
//! - [`storage`]: Repository traits for persistence
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────┐
//! │                    Application Layer                     │
//! │                  (Tauri, CLI, Web API)                   │
//! └─────────────────────────┬───────────────────────────────┘
//!                           │
//! ┌─────────────────────────▼───────────────────────────────┐
//! │                     veracity-core                        │
//! │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────┐  │
//! │  │  ingestion  │  │  analysis   │  │   provenance    │  │
//! │  │  (ports)    │  │  (ports)    │  │   (domain)      │  │
//! │  └─────────────┘  └─────────────┘  └─────────────────┘  │
//! │  ┌─────────────────────────────────────────────────────┐│
//! │  │                    storage (ports)                  ││
//! │  └─────────────────────────────────────────────────────┘│
//! └─────────────────────────────────────────────────────────┘
//! ```

pub mod analysis;
pub mod community;
pub mod content;
pub mod discovery;
pub mod ingestion;
pub mod llm;
pub mod media;
pub mod narrative;
pub mod provenance;
pub mod storage;

// Re-export commonly used types at crate root
pub use analysis::{
    fact_to_kg, resolve_within_document, DeFluffer, ExtractedFact, FactExtractor, KgClaim,
    KgClaimType, KgEntity, KgEntityType, KgLinkSubtype, KgRelation, KgSourceLocation,
};
pub use community::{
    normalize_url, CommunityNote, MatchResult, NoteMatcher, NoteParser, NoteStatus,
};
pub use content::{ArticlePipeline, ExtractedArticle, SourceTier, WeakSignal, WeakSignalDetector};
pub use discovery::{CatalogEntry, Category, FeedCatalog, FeedFinder};
pub use ingestion::{ContentScraper, FeedFetcher, FeedItem, ScrapedContent, WebScrapeFetcher};
pub use media::{
    extract_media_urls_from_html, MediaArtifact, MediaExtractor, MediaMetadata, MediaPlatform,
    MediaType, MismatchSeverity, TimelineMismatch, UrlResolver,
};
pub use narrative::{
    ArticleEmbedding, ClusterConfig, ClusterResult, NarrativeCluster, NarrativeClusterer,
};
pub use provenance::{ChainSummary, EvidenceChain, PrimarySourceHunter, SourceRank};
pub use storage::{ArticleRepository, ClaimRepository, MediaRepository, TopicRepository};

/// Prelude module for convenient imports
pub mod prelude {
    pub use crate::analysis::{DeFluffer, ExtractedFact, FactExtractor};
    pub use crate::community::{CommunityNote, MatchResult, NoteMatcher, NoteStatus};
    pub use crate::content::{
        ArticlePipeline, ExtractedArticle, SourceTier, WeakSignal, WeakSignalDetector,
    };
    pub use crate::discovery::{CatalogEntry, Category, FeedCatalog, FeedFinder};
    pub use crate::ingestion::{ContentScraper, FeedFetcher, FeedItem, ScrapedContent};
    pub use crate::media::{
        MediaArtifact, MediaExtractor, MediaPlatform, MediaType, MismatchSeverity,
        TimelineMismatch, UrlResolver,
    };
    pub use crate::narrative::{
        ClusterConfig, ClusterResult, NarrativeCluster, NarrativeClusterer,
    };
    pub use crate::provenance::{ChainSummary, EvidenceChain, PrimarySourceHunter, SourceRank};
    pub use crate::storage::{
        ArticleRepository, ClaimRepository, MediaRepository, TopicRepository,
    };
    pub use crate::{CoreError, CoreResult};
}

/// Core error type for the veracity-core crate
#[derive(thiserror::Error, Debug)]
pub enum CoreError {
    #[error("Failed to fetch feed: {0}")]
    FeedFetch(String),

    #[error("Failed to parse feed: {0}")]
    FeedParse(String),

    #[error("Failed to scrape content: {0}")]
    ContentScrape(String),

    #[error("Failed to extract readable content: {0}")]
    ReadabilityExtraction(String),

    #[error("Analysis failed: {0}")]
    Analysis(String),

    #[error("LLM inference error: {0}")]
    LlmInference(String),

    #[error("Media extraction error: {0}")]
    MediaExtraction(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("KG extraction error: {0}")]
    KgExtraction(String),
}

/// Result type alias for core operations
pub type CoreResult<T> = Result<T, CoreError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_error_display() {
        let err = CoreError::FeedFetch("connection timeout".to_string());
        assert_eq!(err.to_string(), "Failed to fetch feed: connection timeout");
    }
}
