//! Community Notes routes.

use axum::{
    extract::{Query, State},
    routing::get,
    Json, Router,
};
use serde::{Deserialize, Serialize};
use veracity_core::community::{normalize_url, CommunityNote};

use crate::error::{ApiError, ApiResult};
use crate::AppState;

pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .route("/v1/notes", get(find_notes))
        .route("/v1/stats", get(stats))
        .with_state(state)
}

#[derive(Deserialize)]
struct NotesQuery {
    url: String,
}

#[derive(Serialize)]
struct NotesResponse {
    original_url: String,
    normalized_url: String,
    has_notes: bool,
    count: usize,
    notes: Vec<NoteInfo>,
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

    let notes = state.notes_db.find_by_url(&normalized).await?;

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

#[derive(Serialize)]
struct StatsResponse {
    total_notes: i64,
    helpful_notes: i64,
    version: String,
}

async fn stats(State(state): State<AppState>) -> ApiResult<Json<StatsResponse>> {
    let total = state.notes_db.count().await?;
    let helpful = state.notes_db.count_helpful().await?;

    Ok(Json(StatsResponse {
        total_notes: total,
        helpful_notes: helpful,
        version: env!("CARGO_PKG_VERSION").to_string(),
    }))
}
