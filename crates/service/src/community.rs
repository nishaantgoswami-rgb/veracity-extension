//! Community Notes service operations.

use serde::Deserialize;

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{CommunityNoteInfo, CommunityNoteMatchInfo};

/// Search for Community Notes matching a URL.
pub async fn find_community_notes(
    state: &ServiceState,
    url: &str,
) -> ServiceResult<CommunityNoteMatchInfo> {
    // Try fetching from API first
    match fetch_from_api(state, url).await {
        Ok(info) => {
            tracing::info!(url = %url, has_notes = info.has_notes, source = "api", "Community notes search");
            return Ok(info);
        }
        Err(e) => {
            tracing::warn!(url = %url, error = %e, "API lookup failed, falling back to local matcher");
        }
    }

    // Fallback to local matcher
    let matcher = state.note_matcher.read().await;
    let result = matcher.find(url);

    tracing::info!(url = %url, has_notes = result.has_notes(), source = "local", "Community notes search (fallback)");
    Ok(CommunityNoteMatchInfo::from(result))
}

/// Get the count of loaded community notes.
pub async fn get_community_notes_count(state: &ServiceState) -> ServiceResult<usize> {
    match fetch_stats(state).await {
        Ok(stats) => Ok(stats.total_notes as usize),
        Err(e) => {
            tracing::warn!(error = %e, "API stats failed, falling back to local");
            let matcher = state.note_matcher.read().await;
            Ok(matcher.note_count())
        }
    }
}

// --- Internal helpers ---

/// API response from Community Notes server.
#[derive(Debug, Deserialize)]
struct ApiNotesResponse {
    original_url: String,
    normalized_url: String,
    has_notes: bool,
    count: usize,
    notes: Vec<ApiNoteInfo>,
    best_note: Option<ApiNoteInfo>,
}

#[derive(Debug, Deserialize)]
struct ApiNoteInfo {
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

#[derive(Debug, Deserialize)]
struct ApiStatsResponse {
    total_notes: i64,
    #[allow(dead_code)]
    helpful_notes: i64,
    #[allow(dead_code)]
    version: String,
}

async fn fetch_from_api(
    state: &ServiceState,
    url: &str,
) -> Result<CommunityNoteMatchInfo, ServiceError> {
    let api_url = format!("{}/v1/notes", state.cn_api_url);

    let response = state
        .http_client
        .get(&api_url)
        .query(&[("url", url)])
        .send()
        .await
        .map_err(|e| ServiceError::ApiRequest(format!("Request failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(ServiceError::ApiRequest(format!(
            "API returned status {}",
            response.status()
        )));
    }

    let api_response: ApiNotesResponse = response
        .json()
        .await
        .map_err(|e| ServiceError::ApiRequest(format!("Failed to parse response: {}", e)))?;

    Ok(from_api_response(api_response))
}

async fn fetch_stats(state: &ServiceState) -> Result<ApiStatsResponse, ServiceError> {
    let api_url = format!("{}/v1/stats", state.cn_api_url);

    let response = state
        .http_client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| ServiceError::ApiRequest(format!("Request failed: {}", e)))?;

    if !response.status().is_success() {
        return Err(ServiceError::ApiRequest(format!(
            "API returned status {}",
            response.status()
        )));
    }

    response
        .json()
        .await
        .map_err(|e| ServiceError::ApiRequest(format!("Failed to parse response: {}", e)))
}

fn from_api_response(response: ApiNotesResponse) -> CommunityNoteMatchInfo {
    CommunityNoteMatchInfo {
        original_url: response.original_url,
        normalized_url: response.normalized_url,
        has_notes: response.has_notes,
        exact_match: true,
        note_count: response.count,
        notes: response.notes.into_iter().map(note_from_api).collect(),
        best_note: response.best_note.map(note_from_api),
    }
}

fn note_from_api(note: ApiNoteInfo) -> CommunityNoteInfo {
    CommunityNoteInfo {
        note_id: note.note_id,
        target_url: String::new(),
        note_text: note.note_text,
        status: note.status,
        is_shown: note.is_shown,
        helpful_count: note.helpful_count,
        not_helpful_count: note.not_helpful_count,
        helpful_percentage: note.helpful_percentage,
        summary: note.summary,
        helpfulness_display: note.helpfulness_display,
    }
}
