//! Read state service operations.
//!
//! Currently uses raw SQL via SqlitePool. In Phase 2 this will use a
//! ReadStateRepository trait for multi-backend support.

use crate::error::{ServiceError, ServiceResult};

/// Trait for read state persistence.
///
/// This abstracts the read state storage so that both SQLite (desktop)
/// and PostgreSQL (web) can be used.
#[async_trait::async_trait]
pub trait ReadStateStore: Send + Sync {
    /// Mark an article as read.
    async fn mark_read(&self, article_id: &str) -> Result<bool, String>;

    /// Mark an article as unread.
    async fn mark_unread(&self, article_id: &str) -> Result<bool, String>;

    /// Get all read article IDs (limited to most recent).
    async fn get_read_ids(&self, limit: usize) -> Result<Vec<String>, String>;

    /// Clear all read history.
    async fn clear_history(&self) -> Result<usize, String>;
}

/// Mark an article as read.
pub async fn mark_article_read(
    store: &dyn ReadStateStore,
    article_id: &str,
) -> ServiceResult<bool> {
    store
        .mark_read(article_id)
        .await
        .map_err(|e| ServiceError::Storage(format!("Failed to mark article read: {}", e)))
}

/// Mark an article as unread.
pub async fn mark_article_unread(
    store: &dyn ReadStateStore,
    article_id: &str,
) -> ServiceResult<bool> {
    store
        .mark_unread(article_id)
        .await
        .map_err(|e| ServiceError::Storage(format!("Failed to mark article unread: {}", e)))
}

/// Get all read article IDs.
pub async fn get_read_article_ids(store: &dyn ReadStateStore) -> ServiceResult<Vec<String>> {
    store
        .get_read_ids(1000)
        .await
        .map_err(|e| ServiceError::Storage(format!("Failed to get read articles: {}", e)))
}

/// Clear all read history.
pub async fn clear_read_history(store: &dyn ReadStateStore) -> ServiceResult<usize> {
    store
        .clear_history()
        .await
        .map_err(|e| ServiceError::Storage(format!("Failed to clear read history: {}", e)))
}
