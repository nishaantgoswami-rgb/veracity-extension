//! API route handlers.

use axum::{
    extract::{Query, State},
    middleware,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use veracity_core::community::{normalize_url, CommunityNote};

use crate::auth::{rate_limit_middleware, require_api_key};
use crate::error::{ApiError, ApiResult};
use crate::search::SearchResponse;
use crate::sync::SyncStats;
use crate::AppState;

/// Build the API router.
pub fn router(state: AppState) -> Router<AppState> {
    // Public routes with rate limiting
    let public_routes = Router::new()
        .route("/v1/notes", get(find_notes))
        .route("/v1/search", get(search))
        .route("/v1/stats", get(stats))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ));

    // Admin routes requiring API key
    let admin_routes =
        Router::new()
            .route("/v1/sync", post(trigger_sync))
            .layer(middleware::from_fn_with_state(
                state.clone(),
                require_api_key,
            ));

    // Health check (no auth, no rate limit)
    Router::new()
        .route("/health", get(health))
        .merge(public_routes)
        .merge(admin_routes)
}

// ============================================================================
// Health Check
// ============================================================================

#[derive(Serialize)]
struct HealthResponse {
    status: String,
    version: String,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

// ============================================================================
// Search
// ============================================================================

#[derive(Deserialize)]
struct SearchQuery {
    /// Search query string
    q: String,
    /// Maximum number of results (default: 10)
    #[serde(default = "default_limit")]
    limit: usize,
    /// Search category (general, news, etc.)
    #[serde(default)]
    category: Option<String>,
}

fn default_limit() -> usize {
    10
}

async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<SearchResponse>> {
    if query.q.is_empty() {
        return Err(ApiError::BadRequest("q parameter is required".to_string()));
    }

    if query.q.len() > 500 {
        return Err(ApiError::BadRequest(
            "Query too long (max 500 chars)".to_string(),
        ));
    }

    let limit = query.limit.min(50); // Cap at 50 results

    tracing::debug!(
        query = %query.q,
        limit = limit,
        category = ?query.category,
        "Processing search request"
    );

    let response = state
        .search
        .search(&query.q, limit, query.category.as_deref())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(response))
}

// ============================================================================
// Notes Lookup
// ============================================================================

#[derive(Deserialize)]
struct NotesQuery {
    url: String,
}

#[derive(Serialize)]
struct NotesResponse {
    /// Original URL that was queried
    original_url: String,
    /// Normalized URL used for lookup
    normalized_url: String,
    /// Whether any notes were found
    has_notes: bool,
    /// Number of notes found
    count: usize,
    /// The notes
    notes: Vec<NoteInfo>,
    /// The best note (highest helpful ratio)
    best_note: Option<NoteInfo>,
}

#[derive(Serialize, Clone)]
struct NoteInfo {
    note_id: String,
    note_text: String,
    status: String,
    is_shown: bool,
    helpful_count: u32,
    not_helpful_count: u32,
    helpful_percentage: u32,
    summary: String,
    helpfulness_display: String,
}

impl From<CommunityNote> for NoteInfo {
    fn from(note: CommunityNote) -> Self {
        Self {
            note_id: note.note_id.clone(),
            note_text: note.note_text.clone(),
            status: note.status.display_label().to_string(),
            is_shown: note.is_shown(),
            helpful_count: note.helpful_count,
            not_helpful_count: note.not_helpful_count,
            helpful_percentage: (note.helpful_ratio * 100.0) as u32,
            summary: note.display_summary().to_string(),
            helpfulness_display: note.helpfulness_display(),
        }
    }
}

async fn find_notes(
    State(state): State<AppState>,
    Query(query): Query<NotesQuery>,
) -> ApiResult<Json<NotesResponse>> {
    if query.url.is_empty() {
        return Err(ApiError::BadRequest(
            "url parameter is required".to_string(),
        ));
    }

    let normalized = normalize_url(&query.url);

    tracing::debug!(
        original = %query.url,
        normalized = %normalized,
        "Looking up community notes"
    );

    let notes = state.db.find_by_url(&normalized).await?;

    let note_infos: Vec<NoteInfo> = notes.into_iter().map(NoteInfo::from).collect();

    let best_note = note_infos
        .iter()
        .filter(|n| n.is_shown)
        .max_by_key(|n| n.helpful_percentage)
        .or_else(|| note_infos.first())
        .cloned();

    Ok(Json(NotesResponse {
        original_url: query.url,
        normalized_url: normalized,
        has_notes: !note_infos.is_empty(),
        count: note_infos.len(),
        notes: note_infos,
        best_note,
    }))
}

// ============================================================================
// Stats
// ============================================================================

#[derive(Serialize)]
struct StatsResponse {
    total_notes: i64,
    helpful_notes: i64,
    version: String,
}

async fn stats(State(state): State<AppState>) -> ApiResult<Json<StatsResponse>> {
    let total = state.db.count().await?;
    let helpful = state.db.count_helpful().await?;

    Ok(Json(StatsResponse {
        total_notes: total,
        helpful_notes: helpful,
        version: env!("CARGO_PKG_VERSION").to_string(),
    }))
}

// ============================================================================
// Sync
// ============================================================================

#[derive(Deserialize)]
struct SyncQuery {
    /// Optional date to sync (format: YYYY/MM/DD)
    date: Option<String>,
}

#[derive(Serialize)]
struct SyncResponse {
    success: bool,
    stats: Option<SyncStats>,
    error: Option<String>,
}

async fn trigger_sync(
    State(state): State<AppState>,
    Query(query): Query<SyncQuery>,
) -> ApiResult<Json<SyncResponse>> {
    tracing::info!(date = ?query.date, "Sync triggered via API");

    // Find latest date if not specified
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_info_from() {
        let note = CommunityNote::new("id1", "https://example.com", "Test note text");
        let info = NoteInfo::from(note);

        assert_eq!(info.note_id, "id1");
        assert_eq!(info.helpful_percentage, 0);
    }
}
