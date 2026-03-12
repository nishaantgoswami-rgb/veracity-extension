//! Service layer error types.
//!
//! Platform-agnostic errors that can be converted to Tauri CommandError,
//! Axum API errors, or any other transport-specific error type.

use veracity_core::CoreError;

/// Service layer error type.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Feed fetch failed: {0}")]
    FeedFetch(String),

    #[error("Content scrape failed: {0}")]
    ContentScrape(String),

    #[error("Storage error: {0}")]
    Storage(String),

    #[error("API request failed: {0}")]
    ApiRequest(String),

    #[error("Internal error: {0}")]
    Internal(String),

    #[error("Not found: {0}")]
    NotFound(String),
}

/// Result type alias for service operations.
pub type ServiceResult<T> = Result<T, ServiceError>;

impl From<CoreError> for ServiceError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::FeedFetch(msg) => ServiceError::FeedFetch(msg),
            CoreError::FeedParse(msg) => ServiceError::FeedFetch(msg),
            CoreError::ContentScrape(msg) => ServiceError::ContentScrape(msg),
            CoreError::Storage(msg) => ServiceError::Storage(msg),
            CoreError::InvalidUrl(msg) => ServiceError::InvalidUrl(msg),
            CoreError::Analysis(msg) => ServiceError::Internal(msg),
            CoreError::LlmInference(msg) => ServiceError::Internal(msg),
            CoreError::MediaExtraction(msg) => ServiceError::Internal(msg),
            CoreError::ReadabilityExtraction(msg) => ServiceError::ContentScrape(msg),
            CoreError::Network(e) => ServiceError::ApiRequest(e.to_string()),
            CoreError::Serialization(e) => ServiceError::Internal(e.to_string()),
            CoreError::Io(e) => ServiceError::Internal(e.to_string()),
            CoreError::KgExtraction(msg) => ServiceError::Internal(msg),
        }
    }
}
