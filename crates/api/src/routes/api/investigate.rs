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
use std::convert::Infallible;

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

/// Extract the user_id from the request extensions (set by JWT middleware).
fn get_user_id(axum::extract::State(_): axum::extract::State<AppState>, req: &axum::extract::Request) -> Result<String, axum::response::Response> {
    req.extensions()
        .get::<crate::auth::UserId>()
        .map(|id| id.0.clone())
        .ok_or_else(|| {
            (axum::http::StatusCode::UNAUTHORIZED, "Missing user authentication").into_response()
        })
}

/// POST /investigate — Start an investigation.
async fn start_investigation(
    State(state): State<AppState>,
    req: axum::extract::Json<InvestigateRequest>,
    axum::extract::Request(mut req,
) -> Result<axum::Json<InvestigateResponse>, axum::response::Response> {
    let user_id = get_user_id(State(state.clone()), &req)?;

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
            (axum::http::StatusCode::BAD_GATEWAY, "Failed to start investigation").into_response()
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error");
        return Err((axum::http::StatusCode::BAD_GATEWAY, "Investigation engine returned error").into_response());
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse investigation response");
        (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "Failed to parse response").into_response()
    })?;

    let investigation_id = result
        .get("investigation_id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "Missing investigation ID in response").into_response()
        })?
        .to_string();

    Ok(axum::Json(InvestigateResponse {
        investigation_id,
        status: "started".to_string(),
    }))
}

/// GET /investigate/:id/stream — Stream investigation progress via SSE.
async fn stream_investigation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    mut req: axum::extract::Request,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, axum::response::Response> {
    // Extract user_id from the original request extensions
    let user_id = req.extensions()
        .get::<crate::auth::UserId>()
        .map(|id| id.0.clone())
        .ok_or_else(|| {
            (axum::http::StatusCode::UNAUTHORIZED, "Missing user authentication").into_response()
        })?;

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
            (axum::http::StatusCode::BAD_GATEWAY, "Failed to connect to investigation stream").into_response()
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation stream error");
        return Err((axum::http::StatusCode::BAD_GATEWAY, "Investigation engine stream error").into_response());
    }

    let byte_stream = response.bytes_stream();

    let stream = byte_stream.map(move |chunk| {
        match chunk {
            Ok(bytes) => {
                // Parse SSE events from the chunk
                // SSE format: "event: <name>\ndata: <json>\n\n"
                let text = String::from_utf8_lossy(&bytes);
                for line in text.lines() {
                    if let Some(event) = parse_sse_event(line) {
                        return Ok(event);
                    }
                }
                Ok(Event::default())
            }
            Err(e) => {
                tracing::error!(error = %e, "Error reading stream chunk");
                Ok(Event::default())
            }
        }
    });

    Ok(Sse::new(stream))
}

/// Parse a single line of SSE data into an Event.
fn parse_sse_event(line: &str) -> Option<Event> {
    let line = line.trim();
    if line.starts_with("event:") {
        let event_name = line.trim_start_matches("event:").trim().to_string();
        return Some(Event::default().event(event_name));
    }
    if line.starts_with("data:") {
        let data = line.trim_start_matches("data:").trim().to_string();
        return Some(Event::default().data(data));
    }
    None
}

/// GET /investigate/:id — Get investigation result.
async fn get_investigation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    req: axum::extract::Request,
) -> Result<axum::Json<InvestigationResult>, axum::response::Response> {
    let user_id = get_user_id(State(state.clone()), &req)?;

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
            (axum::http::StatusCode::BAD_GATEWAY, "Failed to get investigation").into_response()
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error");
        return Err((axum::http::StatusCode::BAD_GATEWAY, "Investigation engine returned error").into_response());
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse investigation result");
        (axum::http::StatusCode::INTERNAL_SERVER_ERROR, "Failed to parse response").into_response()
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
        result.get("depth").cloned().unwrap_or(serde_json::Value::String("investigation".to_string()))
    ).unwrap_or(InvestigationDepth::Investigation);

    Ok(axum::Json(InvestigationResult {
        id,
        status,
        query,
        depth,
        result: Some(result),
    }))
}
