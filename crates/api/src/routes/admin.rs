//! Admin routes for managing the API.

use axum::{
    extract::{Query, State},
    routing::post,
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::admin_auth::require_api_key;
use crate::error::ApiResult;
use crate::sync_worker::SyncStats;
use crate::AppState;

#[derive(Deserialize)]
pub struct SyncQuery {
    #[serde(default)]
    date: Option<String>,
}

#[derive(Serialize)]
pub struct SyncResponse {
    pub success: bool,
    pub stats: Option<SyncStats>,
    pub error: Option<String>,
}

async fn trigger_sync(
    State(state): State<AppState>,
    Query(query): Query<SyncQuery>,
) -> ApiResult<Json<SyncResponse>> {
    tracing::info!(date = ?query.date, "Admin sync triggered via API");

    let date = match &query.date {
        Some(d) => d.clone(),
        None => match state.sync_worker.find_latest_date().await {
            Ok(d) => d,
            Err(e) => {
                return Ok(Json(SyncResponse {
                    success: false,
                    stats: None,
                    error: Some(format!("Failed to find latest data date: {}", e)),
                }));
            }
        },
    };

    match state.sync_worker.sync(Some(&date)).await {
        Ok(stats) => Ok(Json(SyncResponse {
            success: true,
            stats: Some(stats),
            error: None,
        })),
        Err(e) => Ok(Json(SyncResponse {
            success: false,
            stats: None,
            error: Some(e.to_string()),
        })),
    }
}

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/sync", post(trigger_sync))
        .layer(axum::middleware::from_fn_with_state(state, require_api_key))
}
