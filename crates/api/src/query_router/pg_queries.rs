//! PostgreSQL query functions for combined query orchestration.
//!
//! These functions do NOT apply timeouts — timeouts are applied by callers in `combined.rs`.
//! All use `sqlx::query_as` (non-macro) for runtime type safety without compile-time DB access.

use serde::{Deserialize, Serialize};

use super::QueryRouterError;

/// Workspace metadata from the `workspaces` table.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct WorkspaceMeta {
    pub id: String,
    pub user_id: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub settings: Option<serde_json::Value>,
}

/// Article row for source document view.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ArticleRow {
    pub id: String,
    pub url: String,
    pub title: Option<String>,
    pub content: Option<String>,
    pub author: Option<String>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub ingested_at: Option<chrono::DateTime<chrono::Utc>>,
    pub word_count: Option<i32>,
    pub subscription_required: bool,
}

/// Subscription gate check result — determines whether a user can access gated content.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct SubscriptionGate {
    pub subscription_required: bool,
    pub user_tier: Option<String>,
    pub subscription_status: Option<String>,
}

/// Monitor configuration row from the `monitors` table.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct MonitorRow {
    pub id: String,
    pub user_id: String,
    pub entity_id: String,
    pub entity_name: Option<String>,
    pub notify_email: bool,
    pub notify_in_app: bool,
    pub frequency: Option<String>,
    pub last_checked_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// LLM interaction row from the `llm_interactions` table.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct LlmInteractionRow {
    pub id: String,
    pub workspace_id: Option<String>,
    pub interaction_type: Option<String>,
    pub model_used: Option<String>,
    pub prompt: Option<String>,
    pub response: Option<String>,
    pub token_count: Option<i32>,
    pub created_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Feed article row joining `articles`, `feed_items`, and `feeds`.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct FeedArticleRow {
    pub id: String,
    pub url: String,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub source_name: Option<String>,
    pub subscription_required: bool,
    pub feed_name: Option<String>,
}

/// Fetch workspace metadata by workspace_id scoped to user_id.
///
/// Query 5.1 from the design doc.
pub async fn fetch_workspace_meta(
    pg: &sqlx::PgPool,
    workspace_id: &str,
    user_id: &str,
) -> Result<WorkspaceMeta, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, user_id, name, description, created_at, updated_at, settings \
         FROM workspaces \
         WHERE id = $1 AND user_id = $2",
    )
    .bind(workspace_id)
    .bind(user_id)
    .fetch_one(pg)
    .await
}

/// Fetch articles associated with a workspace, paginated.
///
/// Query 5.2 from the design doc.
pub async fn fetch_article_sources(
    pg: &sqlx::PgPool,
    workspace_id: &str,
    user_id: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<ArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.id, a.url, a.title, a.content, a.author, a.published_at, \
                a.ingested_at, a.word_count, a.subscription_required \
         FROM articles a \
         JOIN workspace_sources ws ON ws.article_id = a.id \
         WHERE ws.workspace_id = $1 AND a.user_id = $2 \
         ORDER BY a.published_at DESC \
         LIMIT $3 OFFSET $4",
    )
    .bind(workspace_id)
    .bind(user_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pg)
    .await
}

/// Check subscription gate for an article: returns whether the article requires a subscription
/// and what subscription the user currently holds.
///
/// Query 5.3 from the design doc.
pub async fn check_subscription_gate(
    pg: &sqlx::PgPool,
    article_id: &str,
    user_id: &str,
) -> Result<SubscriptionGate, sqlx::Error> {
    let result: Option<SubscriptionGate> = sqlx::query_as(
        "SELECT a.subscription_required, s.tier AS user_tier, s.status AS subscription_status \
         FROM articles a \
         LEFT JOIN LATERAL ( \
             SELECT tier, status FROM subscriptions \
             WHERE user_id = $2 AND status = 'active' \
             LIMIT 1 \
         ) s ON true \
         WHERE a.id = $1",
    )
    .bind(article_id)
    .bind(user_id)
    .fetch_optional(pg)
    .await?;

    Ok(result.unwrap_or(SubscriptionGate {
        subscription_required: false,
        user_tier: None,
        subscription_status: None,
    }))
}

/// Fetch active monitor configurations for a user.
///
/// Query 5.4 from the design doc.
pub async fn fetch_monitor_config(
    pg: &sqlx::PgPool,
    user_id: &str,
) -> Result<Vec<MonitorRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT m.id, m.user_id, m.entity_id, m.entity_name, \
                m.notify_email, m.notify_in_app, m.frequency, m.last_checked_at \
         FROM monitors m \
         WHERE m.user_id = $1 AND m.active = true \
         ORDER BY m.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pg)
    .await
}

/// Fetch a single LLM interaction by ID scoped to user_id.
///
/// Query 5.5 from the design doc.
pub async fn fetch_llm_interaction(
    pg: &sqlx::PgPool,
    interaction_id: &str,
    user_id: &str,
) -> Result<LlmInteractionRow, sqlx::Error> {
    sqlx::query_as(
        "SELECT i.id, i.workspace_id, i.interaction_type, i.model_used, \
                i.prompt, i.response, i.token_count, i.created_at \
         FROM llm_interactions i \
         WHERE i.id = $1 AND i.user_id = $2",
    )
    .bind(interaction_id)
    .bind(user_id)
    .fetch_one(pg)
    .await
}

/// Fetch feed articles for a workspace, paginated.
///
/// Query 5.6 from the design doc.
pub async fn fetch_feed_articles(
    pg: &sqlx::PgPool,
    user_id: &str,
    workspace_id: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<FeedArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT a.id, a.url, a.title, a.summary, a.published_at, \
                a.source_name, a.subscription_required, f.name AS feed_name \
         FROM articles a \
         JOIN feed_items fi ON fi.article_id = a.id \
         JOIN feeds f ON f.id = fi.feed_id \
         WHERE f.user_id = $1 AND fi.workspace_id = $2 \
         ORDER BY a.published_at DESC \
         LIMIT $3 OFFSET $4",
    )
    .bind(user_id)
    .bind(workspace_id)
    .bind(limit)
    .bind(offset)
    .fetch_all(pg)
    .await
}

/// Fetch an article by its ID and user_id (for source document view).
pub async fn fetch_article_by_id(
    pg: &sqlx::PgPool,
    article_id: &str,
    user_id: &str,
) -> Result<Option<ArticleRow>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, url, title, content, author, published_at, ingested_at, word_count, \
                subscription_required \
         FROM articles \
         WHERE id = $1 AND user_id = $2",
    )
    .bind(article_id)
    .bind(user_id)
    .fetch_optional(pg)
    .await
}
