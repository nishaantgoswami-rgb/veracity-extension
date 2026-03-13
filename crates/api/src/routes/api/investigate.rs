//! Investigation engine proxy routes.
//!
//! These routes proxy requests to the Python investigation engine.

use axum::{
    extract::{Path, State},
    response::sse::{Event, Sse},
    routing::{get, post},
    Json, Router,
};
use futures::stream::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

use crate::auth::AuthUser;
use crate::AppState;

/// Investigation depth levels.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvestigationDepth {
    QuickCheck,
    Investigation,
    Deep,
}

/// Request body for starting an investigation.
#[derive(Debug, Deserialize)]
pub struct InvestigateRequest {
    pub query: String,
    pub depth: InvestigationDepth,
}

/// Response from starting an investigation.
#[derive(Debug, Serialize)]
pub struct InvestigateResponse {
    pub investigation_id: String,
    pub status: String,
}

/// Response from getting an investigation result.
#[derive(Debug, Serialize)]
pub struct InvestigationResult {
    pub id: String,
    pub status: String,
    pub query: String,
    pub depth: InvestigationDepth,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
}

/// Build the router for /investigate/* routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/investigate", post(start_investigation))
        .route("/investigate/:id/stream", get(stream_investigation))
        .route("/investigate/:id", get(get_investigation))
}

/// POST /investigate — Start an investigation.
async fn start_investigation(
    State(state): State<AppState>,
    user: AuthUser,
    Json(req): Json<InvestigateRequest>,
) -> Result<Json<InvestigateResponse>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/investigate", engine_url);

    let body = serde_json::json!({
        "query": req.query,
        "depth": req.depth,
    });

    let response = state
        .investigation_client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("X-User-Id", &user_id)
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start investigation");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to start investigation".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse investigation response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    let investigation_id = result
        .get("investigation_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "Missing investigation ID in response".to_string(),
            )
        })?
        .to_string();

    Ok(Json(InvestigateResponse {
        investigation_id,
        status: "started".to_string(),
    }))
}

/// GET /investigate/:id/stream — Stream investigation progress via SSE.
async fn stream_investigation(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<
    Sse<impl Stream<Item = Result<Event, std::convert::Infallible>>>,
    (axum::http::StatusCode, String),
> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/investigate/{}/stream", engine_url, id);

    let response = state
        .investigation_client
        .get(&url)
        .header("X-User-Id", &user_id)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to connect to investigation stream");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to connect to investigation stream".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation stream error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine stream error".to_string(),
        ));
    }

    let byte_stream = response.bytes_stream();

    // Parse SSE events with proper buffering - SSE events can span multiple lines
    let stream = byte_stream.map(move |chunk| {
        match chunk {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                // Parse complete SSE events (event name + data, separated by blank line)
                match parse_sse_event(&text) {
                    Some(event) => Ok(event),
                    None => Ok(Event::default()), // Skip non-event lines
                }
            }
            Err(e) => {
                tracing::error!(error = %e, "Error reading stream chunk");
                Ok(Event::default())
            }
        }
    });

    // Build SSE response
    let sse = Sse::new(stream);
    Ok(sse)
}

/// Parse SSE data into an Event.
/// SSE events have the format: "event: <name>\ndata: <data>\n\n"
/// This function buffers the input and constructs complete events.
fn parse_sse_event(text: &str) -> Option<Event> {
    let mut event_name: Option<Cow<str>> = None;
    let mut data: Option<Cow<str>> = None;

    // Process line by line, looking for event: and data: fields
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            // Blank line marks end of event - construct and return it
            if data.is_some() {
                let mut event = Event::default();
                if let Some(ref name) = event_name {
                    event = event.event(name.to_string());
                }
                if let Some(ref d) = data {
                    event = event.data(d.to_string());
                }
                return Some(event);
            }
            continue;
        }

        if let Some(name) = line.strip_prefix("event:") {
            event_name = Some(name.trim().into());
        } else if let Some(d) = line.strip_prefix("data:") {
            data = Some(d.trim().into());
        }
        // Ignore other lines (comments, etc.)
    }

    // If we have data but no blank line yet, return what we have
    // (this handles the case where data arrives without a trailing blank line)
    if data.is_some() {
        let mut event = Event::default();
        if let Some(ref name) = event_name {
            event = event.event(name.to_string());
        }
        if let Some(ref d) = data {
            event = event.data(d.to_string());
        }
        return Some(event);
    }

    None
}

/// GET /investigate/:id — Get investigation result.
async fn get_investigation(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<InvestigationResult>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/investigate/{}", engine_url, id);

    let response = state
        .investigation_client
        .get(&url)
        .header("X-User-Id", &user_id)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to get investigation");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to get investigation".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse investigation result");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    let id = result
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or(&id)
        .to_string();
    let status = result
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let query = result
        .get("query")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let depth = serde_json::from_value(
        result
            .get("depth")
            .cloned()
            .unwrap_or(serde_json::Value::String("investigation".to_string())),
    )
    .unwrap_or(InvestigationDepth::Investigation);

    Ok(Json(InvestigationResult {
        id,
        status,
        query,
        depth,
        result: Some(result),
    }))
}
