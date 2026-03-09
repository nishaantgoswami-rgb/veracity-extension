//! Data sync routes for cross-device synchronization.

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::auth::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// Sync data request/response.
#[derive(Debug, Serialize, Deserialize)]
pub struct SyncData {
    /// User settings (JSON blob)
    pub settings: Option<serde_json::Value>,
    /// Subscribed news sources
    pub sources: Option<Vec<SourceSync>>,
    /// Last sync timestamp
    pub last_sync: Option<String>,
}

/// Source subscription for sync.
#[derive(Debug, Serialize, Deserialize)]
pub struct SourceSync {
    pub feed_url: String,
    pub source_name: Option<String>,
    pub source_type: Option<String>,
}

/// GET /sync - Get all synced data for user.
async fn get_sync_data(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<SyncData>> {
    // Get user's settings
    let settings = sqlx::query_scalar::<_, Option<String>>(
        "SELECT settings FROM user_profiles WHERE user_id = ?",
    )
    .bind(user.id.to_string())
    .fetch_optional(&state.db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?
    .flatten();

    // Get user's sources
    let sources: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT feed_url, source_name, source_type FROM user_sources WHERE user_id = ?",
    )
    .bind(user.id.to_string())
    .fetch_all(&state.db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(SyncData {
        settings: settings.and_then(|s| serde_json::from_str(&s).ok()),
        sources: Some(
            sources
                .into_iter()
                .map(|(feed_url, source_name, source_type)| SourceSync {
                    feed_url,
                    source_name,
                    source_type,
                })
                .collect(),
        ),
        last_sync: Some(chrono::Utc::now().to_rfc3339()),
    }))
}

/// POST /sync - Update synced data.
async fn post_sync_data(
    State(state): State<AppState>,
    user: AuthUser,
    Json(data): Json<SyncData>,
) -> ApiResult<Json<SyncData>> {
    // Update settings if provided
    if let Some(settings) = &data.settings {
        let settings_json = serde_json::to_string(settings)
            .map_err(|e| ApiError::BadRequest(format!("Invalid settings JSON: {}", e)))?;

        sqlx::query(
            r#"
            INSERT INTO user_profiles (user_id, settings, updated_at)
            VALUES (?, ?, datetime('now'))
            ON CONFLICT(user_id) DO UPDATE SET settings = excluded.settings, updated_at = excluded.updated_at
            "#,
        )
        .bind(user.id.to_string())
        .bind(&settings_json)
        .execute(&state.db.pool)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    }

    // Update sources if provided
    if let Some(sources) = &data.sources {
        // Delete existing sources
        sqlx::query("DELETE FROM user_sources WHERE user_id = ?")
            .bind(user.id.to_string())
            .execute(&state.db.pool)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;

        // Insert new sources
        for source in sources {
            let id = uuid::Uuid::new_v4().to_string();
            sqlx::query(
                r#"
                INSERT INTO user_sources (id, user_id, feed_url, source_name, source_type, created_at)
                VALUES (?, ?, ?, ?, ?, datetime('now'))
                "#,
            )
            .bind(&id)
            .bind(user.id.to_string())
            .bind(&source.feed_url)
            .bind(&source.source_name)
            .bind(&source.source_type)
            .execute(&state.db.pool)
            .await
            .map_err(|e| ApiError::Internal(e.to_string()))?;
        }
    }

    // Return updated data
    get_sync_data(State(state), user).await
}

/// POST /sync/sources - Sync only sources (partial sync).
async fn sync_sources(
    State(state): State<AppState>,
    user: AuthUser,
    Json(sources): Json<Vec<SourceSync>>,
) -> ApiResult<Json<Vec<SourceSync>>> {
    // Replace all sources
    sqlx::query("DELETE FROM user_sources WHERE user_id = ?")
        .bind(user.id.to_string())
        .execute(&state.db.pool)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    for source in &sources {
        let id = uuid::Uuid::new_v4().to_string();
        sqlx::query(
            r#"
            INSERT INTO user_sources (id, user_id, feed_url, source_name, source_type, created_at)
            VALUES (?, ?, ?, ?, ?, datetime('now'))
            "#,
        )
        .bind(&id)
        .bind(user.id.to_string())
        .bind(&source.feed_url)
        .bind(&source.source_name)
        .bind(&source.source_type)
        .execute(&state.db.pool)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    }

    Ok(Json(sources))
}

/// POST /sync/settings - Sync only settings (partial sync).
async fn sync_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Json(settings): Json<serde_json::Value>,
) -> ApiResult<Json<serde_json::Value>> {
    let settings_json = serde_json::to_string(&settings)
        .map_err(|e| ApiError::BadRequest(format!("Invalid settings JSON: {}", e)))?;

    sqlx::query(
        r#"
        INSERT INTO user_profiles (user_id, settings, updated_at)
        VALUES (?, ?, datetime('now'))
        ON CONFLICT(user_id) DO UPDATE SET settings = excluded.settings, updated_at = excluded.updated_at
        "#,
    )
    .bind(user.id.to_string())
    .bind(&settings_json)
    .execute(&state.db.pool)
    .await
    .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(settings))
}

/// Build sync routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(get_sync_data).post(post_sync_data))
        .route("/sources", post(sync_sources))
        .route("/settings", post(sync_settings))
}
