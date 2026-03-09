//! Article service operations.

use url::Url;
use uuid::Uuid;
use veracity_core::storage::Article as CoreArticle;

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{Article, SaveArticleInput};

/// Save an article to the database. Updates if URL already exists.
pub async fn save_article(
    state: &ServiceState,
    input: SaveArticleInput,
) -> ServiceResult<Article> {
    tracing::debug!(url = %input.url, title = %input.title, "Saving article");

    let parsed_url = Url::parse(&input.url)
        .map_err(|e| ServiceError::InvalidUrl(format!("Invalid article URL: {}", e)))?;

    let source_feed_url = input
        .source_feed
        .as_ref()
        .map(|s| Url::parse(s))
        .transpose()
        .map_err(|e| ServiceError::InvalidUrl(format!("Invalid source feed URL: {}", e)))?;

    let published = input
        .published_at
        .as_ref()
        .map(|s| chrono::DateTime::parse_from_rfc3339(s))
        .transpose()
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid published_at date: {}", e)))?
        .map(|dt| dt.with_timezone(&chrono::Utc));

    // Check if article already exists
    let existing = state
        .articles
        .find_by_url(&parsed_url)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    let article = if let Some(mut existing) = existing {
        existing.title = input.title;
        existing.text = input.text;
        existing.raw_text = input.raw_text;
        existing.author = input.author;
        existing.published_at = published;
        existing.emotional_score = input.emotional_score;
        existing.provenance_score = input.provenance_score;
        existing.source_feed = source_feed_url;

        state
            .articles
            .update(&existing)
            .await
            .map_err(|e| ServiceError::Storage(e.to_string()))?;

        tracing::info!(id = %existing.id, "Updated existing article");
        existing
    } else {
        let mut article = CoreArticle::new(parsed_url, input.title, input.text);
        article.raw_text = input.raw_text;
        article.author = input.author;
        article.published_at = published;
        article.emotional_score = input.emotional_score;
        article.provenance_score = input.provenance_score;
        article.source_feed = source_feed_url;

        state
            .articles
            .save(&article)
            .await
            .map_err(|e| ServiceError::Storage(e.to_string()))?;

        tracing::info!(id = %article.id, "Saved new article");
        article
    };

    Ok(Article::from(article))
}

/// Get a stored article by ID.
pub async fn get_article(state: &ServiceState, id: &str) -> ServiceResult<Option<Article>> {
    let uuid = Uuid::parse_str(id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid article ID: {}", e)))?;

    let article = state
        .articles
        .find_by_id(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    Ok(article.map(Article::from))
}

/// Get a stored article by URL.
pub async fn get_article_by_url(state: &ServiceState, url: &str) -> ServiceResult<Option<Article>> {
    let parsed_url = Url::parse(url)
        .map_err(|e| ServiceError::InvalidUrl(format!("Invalid article URL: {}", e)))?;

    let article = state
        .articles
        .find_by_url(&parsed_url)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    Ok(article.map(Article::from))
}

/// Get all stored articles with optional filtering and pagination.
pub async fn get_articles(
    state: &ServiceState,
    source_feed: Option<&str>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> ServiceResult<Vec<Article>> {
    let limit = limit.unwrap_or(50);
    let offset = offset.unwrap_or(0);

    let source_feed_url = source_feed
        .map(|s| Url::parse(s))
        .transpose()
        .map_err(|e| ServiceError::InvalidUrl(format!("Invalid source feed URL: {}", e)))?;

    let articles = state
        .articles
        .find_all(source_feed_url.as_ref(), limit, offset)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(count = articles.len(), "Loaded articles");
    Ok(articles.into_iter().map(Article::from).collect())
}

/// Get recent articles (for "Today" view).
pub async fn get_recent_articles(
    state: &ServiceState,
    limit: Option<usize>,
) -> ServiceResult<Vec<Article>> {
    let limit = limit.unwrap_or(100);

    let articles = state
        .articles
        .find_all(None, limit, 0)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(count = articles.len(), "Loaded recent articles");
    Ok(articles.into_iter().map(Article::from).collect())
}

/// Search articles by text content.
pub async fn search_articles(
    state: &ServiceState,
    query: &str,
    limit: Option<usize>,
) -> ServiceResult<Vec<Article>> {
    let limit = limit.unwrap_or(20);

    let articles = state
        .articles
        .search(query, limit)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    tracing::info!(count = articles.len(), query = %query, "Search returned articles");
    Ok(articles.into_iter().map(Article::from).collect())
}

/// Delete an article by ID.
pub async fn delete_article(state: &ServiceState, id: &str) -> ServiceResult<bool> {
    let uuid = Uuid::parse_str(id)
        .map_err(|e| ServiceError::InvalidInput(format!("Invalid article ID: {}", e)))?;

    let deleted = state
        .articles
        .delete(uuid)
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))?;

    if deleted {
        tracing::info!(article_id = %id, "Deleted article");
    }

    Ok(deleted)
}

/// Get total count of stored articles.
pub async fn get_article_count(state: &ServiceState) -> ServiceResult<usize> {
    state
        .articles
        .count()
        .await
        .map_err(|e| ServiceError::Storage(e.to_string()))
}
