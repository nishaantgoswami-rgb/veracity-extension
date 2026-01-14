//! Data sync routes for cross-device synchronization.

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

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
async fn get_sync_data(State(state): State<AppState>) -> ApiResult<Json<SyncData>> {
    // TODO: Extract user ID from JWT, fetch synced data
    Err(ApiError::Unauthorized("Not authenticated".into()))
}

/// POST /sync - Update synced data.
async fn post_sync_data(
    State(state): State<AppState>,
    Json(data): Json<SyncData>,
) -> ApiResult<Json<SyncData>> {
    // TODO: Extract user ID from JWT, merge and store synced data
    Err(ApiError::Unauthorized("Not authenticated".into()))
}

/// POST /sync/sources - Sync only sources (partial sync).
async fn sync_sources(
    State(state): State<AppState>,
    Json(sources): Json<Vec<SourceSync>>,
) -> ApiResult<Json<Vec<SourceSync>>> {
    // TODO: Merge sources with existing
    Err(ApiError::Unauthorized("Not authenticated".into()))
}

/// POST /sync/settings - Sync only settings (partial sync).
async fn sync_settings(
    State(state): State<AppState>,
    Json(settings): Json<serde_json::Value>,
) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Merge settings with existing
    Err(ApiError::Unauthorized("Not authenticated".into()))
}

/// Build sync routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(get_sync_data).post(post_sync_data))
        .route("/sources", post(sync_sources))
        .route("/settings", post(sync_settings))
}
