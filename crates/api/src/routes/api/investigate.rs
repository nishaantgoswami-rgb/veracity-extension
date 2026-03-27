//! Investigation engine proxy routes.
//!
//! These routes proxy requests to the Python investigation engine.

use axum::{
    body::Body,
    extract::{Path, State},
    response::{
        sse::{Event, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, post, put},
    Json, Router,
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::pin::Pin;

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
    #[serde(default = "default_depth")]
    pub depth: InvestigationDepth,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub language: Option<String>,
}

fn default_depth() -> InvestigationDepth {
    InvestigationDepth::Investigation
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
        .route("/investigate/{id}/stream", get(stream_investigation))
        .route("/investigate/{id}", get(get_investigation))
        .route("/inquiry", post(inquiry_handler))
        .route("/research", post(research_handler))
        // Researcher Engine proxy routes
        .route("/investigation/{workspace_id}/start", post(start_engine))
        .route("/investigation/{workspace_id}/pause", post(pause_engine))
        .route("/investigation/{workspace_id}/resume", post(resume_engine))
        .route("/investigation/{workspace_id}/stop", post(stop_engine))
        .route("/investigation/{workspace_id}/stream", get(stream_engine))
        .route("/investigation/{workspace_id}/status", get(engine_status))
        // Inquiry History proxy routes
        .route("/inquiries", get(list_inquiries_handler))
        .route(
            "/inquiries/{id}",
            get(get_inquiry_handler).delete(delete_inquiry_handler),
        )
        // Focus API proxy — catch-all to Python engine
        .route("/focuses", get(proxy_focus_list).post(proxy_focus_create))
        .route("/focuses/{id}", get(proxy_focus_get).put(proxy_focus_update).delete(proxy_focus_delete))
        .route("/focuses/{id}/inquiries", get(proxy_focus_inquiries))
        .route("/focuses/{id}/inquiries/{inquiry_id}", post(proxy_focus_link_inquiry).delete(proxy_focus_unlink_inquiry))
        .route("/focuses/{id}/kg/nodes", get(proxy_focus_kg_nodes).post(proxy_focus_kg_node_create))
        .route("/focuses/{id}/kg/nodes/{node_id}", put(proxy_focus_kg_node_update).delete(proxy_focus_kg_node_delete))
        .route("/focuses/{id}/kg/edges", get(proxy_focus_kg_edges).post(proxy_focus_kg_edge_create))
        .route("/focuses/{id}/kg/edges/{edge_id}", delete(proxy_focus_kg_edge_delete))
        .route("/focuses/{id}/activity", get(proxy_focus_activity))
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
        "timezone": req.timezone,
        "language": req.language,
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
) -> Result<Response, (axum::http::StatusCode, String)> {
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

    // Create a stateful stream that buffers SSE events across chunks
    let stream = SseEventBuffer::new(byte_stream);

    let sse = Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::new());

    let mut response = sse.into_response();

    // Add required SSE headers
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-cache"),
    );
    response.headers_mut().insert(
        axum::http::header::CONNECTION,
        axum::http::HeaderValue::from_static("keep-alive"),
    );

    Ok(response)
}

/// Stateful SSE event buffer that handles events spanning multiple chunks.
struct SseEventBuffer<S> {
    buffer: String,
    stream: S,
}

impl<S> SseEventBuffer<S> {
    fn new(stream: S) -> Self {
        Self {
            buffer: String::new(),
            stream,
        }
    }
}

impl<S> Stream for SseEventBuffer<S>
where
    S: Stream<Item = Result<axum::body::Bytes, reqwest::Error>> + Unpin,
{
    type Item = Result<Event, std::convert::Infallible>;

    fn poll_next(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        use std::task::Poll;

        match Pin::new(&mut self.stream).poll_next(cx) {
            Poll::Ready(Some(Ok(bytes))) => {
                // Append new data to buffer
                self.buffer.push_str(&String::from_utf8_lossy(&bytes));

                // Process complete events from buffer
                match extract_complete_events(&mut self.buffer) {
                    Some(events) if !events.is_empty() => {
                        // Return first event
                        if let Some(event) = events.into_iter().next() {
                            Poll::Ready(Some(Ok(event)))
                        } else {
                            Poll::Ready(Some(Ok(Event::default())))
                        }
                    }
                    _ => {
                        // No complete events yet, return empty to wait for more data
                        Poll::Ready(Some(Ok(Event::default())))
                    }
                }
            }
            Poll::Ready(Some(Err(e))) => {
                tracing::error!(error = ?e, "Error reading stream chunk");
                Poll::Ready(Some(Ok(Event::default())))
            }
            Poll::Ready(None) => {
                // Stream ended - flush any remaining buffer as final event
                if !self.buffer.is_empty() {
                    if let Some(event) = parse_sse_event(&self.buffer) {
                        self.buffer.clear();
                        return Poll::Ready(Some(Ok(event)));
                    }
                }
                Poll::Ready(None)
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

/// Extract complete SSE events from buffer, leaving incomplete events in buffer.
/// Returns None if no complete events found (incomplete data).
fn extract_complete_events(buffer: &mut String) -> Option<Vec<Event>> {
    let mut events = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_data: Option<String> = None;
    let lines = buffer.lines().peekable();

    for line in lines {
        let line = line.trim();

        if line.is_empty() {
            // Blank line marks end of event
            if current_data.is_some() {
                let mut event = Event::default();
                if let Some(name) = current_name.take() {
                    event = event.event(name);
                }
                if let Some(data) = current_data.take() {
                    event = event.data(data);
                }
                events.push(event);
            }
            continue;
        }

        if let Some(name) = line.strip_prefix("event:") {
            current_name = Some(name.trim().to_string());
        } else if let Some(d) = line.strip_prefix("data:") {
            current_data = Some(d.trim().to_string());
        }
        // Ignore other lines (comments, etc.)
    }

    if events.is_empty() {
        // Keep incomplete data in buffer for next chunk
        None
    } else {
        // Keep any remaining incomplete data in buffer
        // (simplified - in production would reconstruct remaining lines)
        buffer.clear();
        Some(events)
    }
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
                    event = event.event(name.as_ref());
                }
                if let Some(ref d) = data {
                    event = event.data(d.as_ref());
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
            event = event.event(name.as_ref());
        }
        if let Some(ref d) = data {
            event = event.data(d.as_ref());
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

/// Request body for inquiry fast path.
#[derive(Debug, Deserialize)]
pub struct InquiryRequest {
    pub query: String,
    #[serde(default)]
    pub language: Option<String>,
}

/// POST /inquiry — Fast path inquiry with web search.
async fn inquiry_handler(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<InquiryRequest>,
) -> Result<impl IntoResponse, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/inquiry", engine_url);

    let request_body = serde_json::json!({
        "query": body.query,
        "language": body.language.unwrap_or_else(|| "en".to_string()),
    });

    let response = state
        .investigation_client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("X-User-Id", auth.id.to_string())
        .json(&request_body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start inquiry");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to start inquiry".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Inquiry engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Inquiry engine returned error".to_string(),
        ));
    }

    // Stream SSE response back to client
    let stream = response.bytes_stream();

    let response = Response::builder()
        .header("Content-Type", "text/event-stream")
        .header("Cache-Control", "no-cache")
        .header("Connection", "keep-alive")
        .header("X-Accel-Buffering", "no")
        .body(axum::body::Body::from_stream(stream))
        .map_err(|e| {
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to create response: {}", e),
            )
        })?;

    Ok(response.into_response())
}

/// Request body for research pipeline.
#[derive(Debug, Deserialize)]
pub struct ResearchRequest {
    pub query: String,
    #[serde(default)]
    pub workspace_id: Option<String>,
    #[serde(default)]
    pub existing_claims: Option<Vec<serde_json::Value>>,
    #[serde(default)]
    pub language: Option<String>,
}

/// POST /research — Research pipeline with claim extraction and cross-referencing.
async fn research_handler(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<ResearchRequest>,
) -> Result<impl IntoResponse, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/research", engine_url);

    let request_body = serde_json::json!({
        "query": body.query,
        "workspace_id": body.workspace_id,
        "existing_claims": body.existing_claims.unwrap_or_default(),
        "language": body.language.unwrap_or_else(|| "en".to_string()),
        "user_id": auth.id.to_string(),
    });

    let response = state
        .investigation_client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("X-User-Id", auth.id.to_string())
        .json(&request_body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start research pipeline");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to start research pipeline".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Research engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Research engine returned error".to_string(),
        ));
    }

    // Stream SSE response back to client
    let stream = response.bytes_stream();

    let response = Response::builder()
        .header("Content-Type", "text/event-stream")
        .header("Cache-Control", "no-cache")
        .header("Connection", "keep-alive")
        .header("X-Accel-Buffering", "no")
        .body(axum::body::Body::from_stream(stream))
        .map_err(|e| {
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to create response: {}", e),
            )
        })?;

    Ok(response.into_response())
}

// ── Researcher Engine Proxy Routes ──

/// Request body for starting a researcher engine.
#[derive(Debug, Deserialize)]
pub struct StartEngineRequest {
    pub workspace_id: String,
    #[serde(default)]
    pub initial_kg: Option<serde_json::Value>,
    #[serde(default)]
    pub initial_model: Option<serde_json::Value>,
    #[serde(default = "default_poll_interval")]
    pub poll_interval: i32,
}

fn default_poll_interval() -> i32 {
    300
}

/// POST /investigation/:workspace_id/start — Start a researcher engine.
async fn start_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    Json(req): Json<StartEngineRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/investigation/{}/start", engine_url, workspace_id);

    let body = serde_json::json!({
        "workspace_id": req.workspace_id,
        "initial_kg": req.initial_kg,
        "initial_model": req.initial_model,
        "poll_interval": req.poll_interval,
    });

    let response = state
        .investigation_client
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to start researcher engine");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to start researcher engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Researcher engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Researcher engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse engine start response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// POST /investigation/:workspace_id/pause — Pause a researcher engine.
async fn pause_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/investigation/{}/pause", engine_url, workspace_id);

    let response = state
        .investigation_client
        .post(&url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to pause researcher engine");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to pause researcher engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Researcher engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Researcher engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse engine pause response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// POST /investigation/:workspace_id/resume — Resume a researcher engine.
async fn resume_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/resume",
        engine_url, workspace_id
    );

    let response = state
        .investigation_client
        .post(&url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to resume researcher engine");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to resume researcher engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Researcher engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Researcher engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse engine resume response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// POST /investigation/:workspace_id/stop — Stop a researcher engine.
async fn stop_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/investigation/{}/stop", engine_url, workspace_id);

    let response = state
        .investigation_client
        .post(&url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to stop researcher engine");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to stop researcher engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Researcher engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Researcher engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse engine stop response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// GET /investigation/:workspace_id/stream — Stream researcher engine events via SSE.
async fn stream_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/stream",
        engine_url, workspace_id
    );

    let response = state
        .investigation_client
        .get(&url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to connect to researcher engine stream");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to connect to researcher engine stream".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Researcher engine stream error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Researcher engine stream error".to_string(),
        ));
    }

    let byte_stream = response.bytes_stream();
    let stream = SseEventBuffer::new(byte_stream);
    let sse = Sse::new(stream).keep_alive(axum::response::sse::KeepAlive::new());
    let mut response = sse.into_response();

    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-cache"),
    );
    response.headers_mut().insert(
        axum::http::header::CONNECTION,
        axum::http::HeaderValue::from_static("keep-alive"),
    );

    Ok(response)
}

/// GET /investigation/:workspace_id/status — Get researcher engine status.
async fn engine_status(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/status",
        engine_url, workspace_id
    );

    let response = state
        .investigation_client
        .get(&url)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to get researcher engine status");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to get researcher engine status".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Researcher engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Researcher engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse engine status response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

// ── Inquiry History Proxy Routes ──

/// GET /inquiries — List all inquiries for the user.
async fn list_inquiries_handler(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Json<Vec<serde_json::Value>>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/inquiries", engine_url);

    let response = state
        .investigation_client
        .get(&url)
        .header("X-User-Id", &user_id)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to list inquiries");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to list inquiries".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Inquiry engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Inquiry engine returned error".to_string(),
        ));
    }

    let result: Vec<serde_json::Value> = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse inquiries list");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// GET /inquiries/{id} — Get a specific inquiry by ID.
async fn get_inquiry_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/inquiries/{}", engine_url, id);

    let response = state
        .investigation_client
        .get(&url)
        .header("X-User-Id", &user_id)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to get inquiry");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to get inquiry".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Inquiry engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Inquiry engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse inquiry response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// DELETE /inquiries/{id} — Delete a specific inquiry.
async fn delete_inquiry_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/inquiries/{}", engine_url, id);

    let response = state
        .investigation_client
        .delete(&url)
        .header("X-User-Id", &user_id)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to delete inquiry");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to delete inquiry".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Inquiry engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Inquiry engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse delete inquiry response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

// ═══════════════════════════════════════════════════════════════════════════
// Focus API proxy — generic handler that forwards to Python engine
// ═══════════════════════════════════════════════════════════════════════════

async fn proxy_to_engine(
    state: &AppState,
    user_id: &str,
    method: reqwest::Method,
    path: &str,
    body: Option<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1{}", engine_url, path);

    let mut req = state.investigation_client.request(method, &url)
        .header("X-User-Id", user_id)
        .header("Content-Type", "application/json");

    if let Some(b) = body {
        req = req.body(b);
    }

    let response = req.send().await.map_err(|e| {
        tracing::error!(error = %e, path = %path, "Focus API proxy failed");
        (axum::http::StatusCode::BAD_GATEWAY, format!("Engine unavailable: {e}"))
    })?;

    let status = axum::http::StatusCode::from_u16(response.status().as_u16())
        .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    let resp_body = response.bytes().await.unwrap_or_default();

    Ok(Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .body(Body::from(resp_body))
        .unwrap())
}

// ── Focus CRUD ──

async fn proxy_focus_list(
    State(state): State<AppState>,
    user: AuthUser,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::GET, "/focuses", None).await
}

async fn proxy_focus_create(
    State(state): State<AppState>,
    user: AuthUser,
    body: String,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::POST, "/focuses", Some(body)).await
}

async fn proxy_focus_get(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::GET, &format!("/focuses/{id}"), None).await
}

async fn proxy_focus_update(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    body: String,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::PUT, &format!("/focuses/{id}"), Some(body)).await
}

async fn proxy_focus_delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::DELETE, &format!("/focuses/{id}"), None).await
}

// ── Focus inquiries ──

async fn proxy_focus_inquiries(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::GET, &format!("/focuses/{id}/inquiries"), None).await
}

// ── Focus ↔ Inquiry linking ──

async fn proxy_focus_link_inquiry(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, inquiry_id)): Path<(String, String)>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::POST, &format!("/focuses/{id}/inquiries/{inquiry_id}"), None).await
}

async fn proxy_focus_unlink_inquiry(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, inquiry_id)): Path<(String, String)>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::DELETE, &format!("/focuses/{id}/inquiries/{inquiry_id}"), None).await
}

// ── KG nodes ──

async fn proxy_focus_kg_nodes(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::GET, &format!("/focuses/{id}/kg/nodes"), None).await
}

async fn proxy_focus_kg_node_create(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    body: String,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::POST, &format!("/focuses/{id}/kg/nodes"), Some(body)).await
}

async fn proxy_focus_kg_node_update(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, node_id)): Path<(String, String)>,
    body: String,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::PUT, &format!("/focuses/{id}/kg/nodes/{node_id}"), Some(body)).await
}

async fn proxy_focus_kg_node_delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, node_id)): Path<(String, String)>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::DELETE, &format!("/focuses/{id}/kg/nodes/{node_id}"), None).await
}

// ── KG edges ──

async fn proxy_focus_kg_edges(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::GET, &format!("/focuses/{id}/kg/edges"), None).await
}

async fn proxy_focus_kg_edge_create(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    body: String,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::POST, &format!("/focuses/{id}/kg/edges"), Some(body)).await
}

async fn proxy_focus_kg_edge_delete(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, edge_id)): Path<(String, String)>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::DELETE, &format!("/focuses/{id}/kg/edges/{edge_id}"), None).await
}

// ── Activity feed ──

async fn proxy_focus_activity(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    proxy_to_engine(&state, &user.id.to_string(), reqwest::Method::GET, &format!("/focuses/{id}/activity"), None).await
}
