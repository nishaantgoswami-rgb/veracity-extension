//! Read state service operations.

use uuid::Uuid;
use veracity_core::storage::ReadStateRepository;

use crate::error::{ServiceError, ServiceResult};

/// Mark an article as read.
pub async fn mark_article_read(
    repo: &dyn ReadStateRepository,
    article_id: Uuid,
    user_id: Option<Uuid>,
) -> ServiceResult<bool> {
    repo.mark_read(article_id, user_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

/// Mark an article as unread.
pub async fn mark_article_unread(
    repo: &dyn ReadStateRepository,
    article_id: Uuid,
    user_id: Option<Uuid>,
) -> ServiceResult<bool> {
    repo.mark_unread(article_id, user_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

/// Get recently-read article IDs.
pub async fn get_read_article_ids(
    repo: &dyn ReadStateRepository,
    user_id: Option<Uuid>,
) -> ServiceResult<Vec<Uuid>> {
    repo.get_read_ids(user_id, 1000)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}

/// Clear all read history.
pub async fn clear_read_history(
    repo: &dyn ReadStateRepository,
    user_id: Option<Uuid>,
) -> ServiceResult<usize> {
    repo.clear_history(user_id)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}
