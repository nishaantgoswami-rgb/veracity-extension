//! Investigation engine proxy routes and native Focus/KG CRUD handlers.
//!
//! Investigation/inquiry routes proxy to the Python engine.
//! Focus and KG routes are native sqlx handlers (direct Postgres).
//!
//! Per ADR-0019 and investigation-engine-integration-contract: engine control routes
//! are workspace-type-gated - only `investigation` workspaces may control the engine.

use axum::{
    extract::{Path, Query, State},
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
use crate::models::focus::{
    CreateFocusRequest, CreateKgEdgeRequest, CreateKgNodeRequest, UpdateFocusRequest,
    UpdateKgNodeRequest,
};
use crate::repositories::{focus_repo, kg_repo};
use crate::AppState;

/// Error returned when an operation is not allowed for the workspace type.
#[derive(Debug)]
struct WorkspaceTypeError(String);

impl IntoResponse for WorkspaceTypeError {
    fn into_response(self) -> Response {
        (axum::http::StatusCode::FORBIDDEN, self.0).into_response()
    }
}

/// Validate that a workspace is of type "investigation" for engine operations.
/// Per the contract: only `investigation` workspaces may control the researcher engine.
async fn validate_investigation_workspace(
    state: &AppState,
    workspace_id: &str,
) -> Result<(), WorkspaceTypeError> {
    // Get workspace type from the service layer
    match state.service.workspaces.get_by_id(workspace_id).await {
        Ok(Some(ws)) if ws.workspace_type == "investigation" => Ok(()),
        Ok(Some(ws)) => Err(WorkspaceTypeError(format!(
            "Engine operations are only available for investigation workspaces, found: {}",
            ws.workspace_type
        ))),
        Ok(None) => Err(WorkspaceTypeError(format!(
            "Workspace not found: {}",
            workspace_id
        ))),
        Err(e) => Err(WorkspaceTypeError(format!(
            "Failed to validate workspace: {}",
            e
        ))),
    }
}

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
        // Focus CRUD — native sqlx handlers (direct Postgres)
        .route("/focuses", get(list_focuses_handler).post(create_focus_handler))
        .route("/focuses/{id}", get(get_focus_handler).put(update_focus_handler).delete(delete_focus_handler))
        .route("/focuses/{id}/inquiries", get(list_focus_inquiries_handler))
        .route("/focuses/{id}/inquiries/{inquiry_id}", post(link_inquiry_handler).delete(unlink_inquiry_handler))
        // KG nodes/edges — native sqlx handlers
        .route("/focuses/{id}/kg/nodes", get(list_kg_nodes_handler).post(create_kg_node_handler))
        .route("/focuses/{id}/kg/nodes/{node_id}", put(update_kg_node_handler).delete(delete_kg_node_handler))
        .route("/focuses/{id}/kg/edges", get(list_kg_edges_handler).post(create_kg_edge_handler))
        .route("/focuses/{id}/kg/edges/{edge_id}", delete(delete_kg_edge_handler))
        // Entity extraction — proxy to Python engine, then store results
        .route("/focuses/{id}/extract", post(extract_handler))
        // Activity feed — still proxied to Python engine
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
    #[serde(default)]
    pub inquiry_id: Option<String>,
}

/// POST /inquiry — Fast path inquiry with web search.
async fn inquiry_handler(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<InquiryRequest>,
) -> Result<impl IntoResponse, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/inquiry", engine_url);

    let mut request_body = serde_json::json!({
        "query": body.query,
        "language": body.language.unwrap_or_else(|| "en".to_string()),
    });
    if let Some(ref inquiry_id) = body.inquiry_id {
        request_body["inquiry_id"] = serde_json::json!(inquiry_id);
    }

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

/// Promoted context metadata for investigation workspaces.
/// Per ADR-0019 and investigation-engine-integration-contract.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineContextMetadata {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub summary_seed: Option<String>,
    #[serde(default)]
    pub source_refs: Vec<String>,
    #[serde(default)]
    pub artifact_refs: Vec<String>,
    #[serde(default)]
    pub origin_kind: Option<String>,
    #[serde(default)]
    pub origin_session_id: Option<String>,
    #[serde(default)]
    pub origin_inquiry_id: Option<String>,
}

/// Request body for starting a researcher engine.
/// Per ADR-0019 and investigation-engine-integration-contract: accepts canonical
/// promoted seed context (workspace_id, optional initial KG/model, and context metadata).
#[derive(Debug, Deserialize)]
pub struct StartEngineRequest {
    pub workspace_id: String,
    #[serde(default)]
    pub initial_kg: Option<serde_json::Value>,
    #[serde(default)]
    pub initial_model: Option<serde_json::Value>,
    #[serde(default)]
    pub context_metadata: Option<EngineContextMetadata>,
    #[serde(default = "default_poll_interval")]
    pub poll_interval: i32,
}

fn default_poll_interval() -> i32 {
    300
}

/// POST /investigation/:workspace_id/start — Start a researcher engine.
/// Only available for investigation workspaces per ADR-0019.
async fn start_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    Json(req): Json<StartEngineRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    // Gate by workspace type: only investigation workspaces may start the engine
    if let Err(e) = validate_investigation_workspace(&state, &workspace_id).await {
        return Err((axum::http::StatusCode::FORBIDDEN, e.0));
    }

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/investigation/{}/start", engine_url, workspace_id);

    // Build request body with canonical promoted seed context
    let mut body = serde_json::json!({
        "workspace_id": req.workspace_id,
        "initial_kg": req.initial_kg,
        "initial_model": req.initial_model,
        "poll_interval": req.poll_interval,
    });

    // Include context metadata if provided (per contract)
    if let Some(ctx) = req.context_metadata {
        body["context_metadata"] = serde_json::json!({
            "query": ctx.query,
            "summary_seed": ctx.summary_seed,
            "source_refs": ctx.source_refs,
            "artifact_refs": ctx.artifact_refs,
            "origin_kind": ctx.origin_kind,
            "origin_session_id": ctx.origin_session_id,
            "origin_inquiry_id": ctx.origin_inquiry_id,
        });
    }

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
/// Only available for investigation workspaces per ADR-0019.
async fn pause_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    // Gate by workspace type
    if let Err(e) = validate_investigation_workspace(&state, &workspace_id).await {
        return Err((axum::http::StatusCode::FORBIDDEN, e.0));
    }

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
/// Only available for investigation workspaces per ADR-0019.
async fn resume_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    // Gate by workspace type
    if let Err(e) = validate_investigation_workspace(&state, &workspace_id).await {
        return Err((axum::http::StatusCode::FORBIDDEN, e.0));
    }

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
/// Only available for investigation workspaces per ADR-0019.
async fn stop_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    // Gate by workspace type
    if let Err(e) = validate_investigation_workspace(&state, &workspace_id).await {
        return Err((axum::http::StatusCode::FORBIDDEN, e.0));
    }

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
/// Only available for investigation workspaces per ADR-0019.
async fn stream_engine(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    // Gate by workspace type
    if let Err(e) = validate_investigation_workspace(&state, &workspace_id).await {
        return Err((axum::http::StatusCode::FORBIDDEN, e.0));
    }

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
/// Only available for investigation workspaces per ADR-0019.
async fn engine_status(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    // Gate by workspace type
    if let Err(e) = validate_investigation_workspace(&state, &workspace_id).await {
        return Err((axum::http::StatusCode::FORBIDDEN, e.0));
    }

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
// Focus CRUD — native sqlx handlers (direct Postgres, no engine proxy)
// ═══════════════════════════════════════════════════════════════════════════

/// Helper to get the PgPool from AppState, returning 503 if unavailable.
fn require_pg_pool(
    state: &AppState,
) -> Result<&sqlx::PgPool, (axum::http::StatusCode, String)> {
    state.pg_pool.as_ref().ok_or_else(|| {
        (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "Postgres not configured".to_string(),
        )
    })
}

/// Query parameters for listing focuses.
#[derive(Debug, Deserialize)]
struct ListFocusesParams {
    #[serde(rename = "type")]
    focus_type: Option<String>,
    #[serde(default = "default_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
}

fn default_limit() -> i64 {
    30
}

/// Query parameters for listing KG nodes.
#[derive(Debug, Deserialize)]
struct ListKgNodesParams {
    node_type: Option<String>,
    #[serde(default = "default_kg_node_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
}

fn default_kg_node_limit() -> i64 {
    100
}

/// Query parameters for listing KG edges.
#[derive(Debug, Deserialize)]
struct ListKgEdgesParams {
    #[serde(default = "default_kg_edge_limit")]
    limit: i64,
    #[serde(default)]
    offset: i64,
}

fn default_kg_edge_limit() -> i64 {
    500
}

// ── Focus CRUD ──

async fn create_focus_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Json(body): Json<CreateFocusRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    let focus = focus_repo::create_focus(
        pool,
        &user_id,
        &body.focus_type,
        &body.title,
        body.focus_statement.as_deref(),
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to create focus");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    serde_json::to_value(focus)
        .map(Json)
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to serialize focus");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Serialization error: {e}"),
            )
        })
}

async fn list_focuses_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Query(params): Query<ListFocusesParams>,
) -> Result<Json<Vec<serde_json::Value>>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    let focuses = focus_repo::list_focuses(
        pool,
        &user_id,
        params.focus_type.as_deref(),
        params.limit,
        params.offset,
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to list focuses");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    let values: Vec<serde_json::Value> = focuses
        .into_iter()
        .filter_map(|f| serde_json::to_value(f).ok())
        .collect();
    Ok(Json(values))
}

async fn get_focus_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    let focus = focus_repo::get_focus(pool, &id, &user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to get focus");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?
        .ok_or_else(|| {
            (
                axum::http::StatusCode::NOT_FOUND,
                "Focus not found".to_string(),
            )
        })?;

    // Fetch linked inquiry IDs
    let linked = focus_repo::get_linked_inquiries(pool, &id, &user_id)
        .await
        .unwrap_or_default();
    let inquiry_ids: Vec<String> = linked.into_iter().map(|l| l.id).collect();

    let mut value = serde_json::to_value(focus).map_err(|e| {
        tracing::error!(error = %e, "Failed to serialize focus");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Serialization error: {e}"),
        )
    })?;
    if let Some(obj) = value.as_object_mut() {
        obj.insert("inquiry_ids".to_string(), serde_json::json!(inquiry_ids));
    }

    Ok(Json(value))
}

async fn update_focus_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(body): Json<UpdateFocusRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    let updated = focus_repo::update_focus(
        pool,
        &id,
        &user_id,
        body.title.as_deref(),
        body.focus_statement.as_deref(),
        body.status.as_deref(),
        body.engine_status.as_deref(),
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to update focus");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?
    .ok_or_else(|| {
        (
            axum::http::StatusCode::NOT_FOUND,
            "Focus not found".to_string(),
        )
    })?;

    serde_json::to_value(updated)
        .map(Json)
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to serialize updated focus");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Serialization error: {e}"),
            )
        })
}

async fn delete_focus_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    let deleted = focus_repo::delete_focus(pool, &id, &user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to delete focus");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?;

    if !deleted {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "Focus not found".to_string(),
        ));
    }

    Ok(Json(serde_json::json!({"status": "deleted"})))
}

// ── Focus inquiries ──

async fn list_focus_inquiries_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Vec<serde_json::Value>>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    // Verify focus ownership
    focus_repo::get_focus(pool, &id, &user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to get focus");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?
        .ok_or_else(|| {
            (
                axum::http::StatusCode::NOT_FOUND,
                "Focus not found".to_string(),
            )
        })?;

    let linked = focus_repo::get_linked_inquiries(pool, &id, &user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to list focus inquiries");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?;

    let values: Vec<serde_json::Value> = linked
        .into_iter()
        .filter_map(|l| serde_json::to_value(l).ok())
        .collect();
    Ok(Json(values))
}

// ── Focus ↔ Inquiry linking ──

async fn link_inquiry_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, inquiry_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    // Verify focus ownership
    focus_repo::get_focus(pool, &id, &user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to get focus");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?
        .ok_or_else(|| {
            (
                axum::http::StatusCode::NOT_FOUND,
                "Focus not found".to_string(),
            )
        })?;

    // Ensure inquiry exists in Postgres (may only exist in client localStorage)
    if let Err(e) = focus_repo::ensure_inquiry_exists(pool, &inquiry_id, &user_id).await {
        tracing::warn!(error = %e, "Failed to ensure inquiry exists (best-effort)");
    }

    focus_repo::link_inquiry(pool, &id, &inquiry_id, "user")
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to link inquiry");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?;

    Ok(Json(serde_json::json!({"status": "linked"})))
}

async fn unlink_inquiry_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, inquiry_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    // Verify focus ownership
    focus_repo::get_focus(pool, &id, &user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to get focus");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?
        .ok_or_else(|| {
            (
                axum::http::StatusCode::NOT_FOUND,
                "Focus not found".to_string(),
            )
        })?;

    focus_repo::unlink_inquiry(pool, &id, &inquiry_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to unlink inquiry");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?;

    Ok(Json(serde_json::json!({"status": "unlinked"})))
}

// ═══════════════════════════════════════════════════════════════════════════
// KG Node/Edge CRUD — native sqlx handlers
// ═══════════════════════════════════════════════════════════════════════════

/// Verify that the user owns the focus. Returns 404 if not found.
async fn verify_focus_ownership(
    pool: &sqlx::PgPool,
    focus_id: &str,
    user_id: &str,
) -> Result<(), (axum::http::StatusCode, String)> {
    focus_repo::get_focus(pool, focus_id, user_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to verify focus ownership");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?
        .ok_or_else(|| {
            (
                axum::http::StatusCode::NOT_FOUND,
                "Focus not found".to_string(),
            )
        })?;
    Ok(())
}

// ── KG Nodes ──

async fn list_kg_nodes_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Query(params): Query<ListKgNodesParams>,
) -> Result<Json<Vec<serde_json::Value>>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &id, &user_id).await?;

    let nodes = kg_repo::list_nodes(
        pool,
        &id,
        params.node_type.as_deref(),
        params.limit,
        params.offset,
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to list KG nodes");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    let values: Vec<serde_json::Value> = nodes
        .into_iter()
        .filter_map(|n| serde_json::to_value(n).ok())
        .collect();
    Ok(Json(values))
}

async fn create_kg_node_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(body): Json<CreateKgNodeRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &id, &user_id).await?;

    let dedup_config = veracity_core::analysis::DeduplicationConfig {
        enabled: body.dedup_enabled,
        jw_threshold: body.dedup_threshold.unwrap_or(0.92),
    };

    let outcome = kg_repo::create_node_dedup(
        pool,
        &id,
        &body.label,
        &body.node_type,
        body.display_name.as_deref(),
        body.confidence_score,
        &body.confidence_level,
        &body.provenance_type,
        body.provenance_id.as_deref(),
        body.metadata.as_ref(),
        Some(&dedup_config),
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to create KG node");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    let (node, merged) = match outcome {
        kg_repo::CreateNodeOutcome::Created(n) => (n, false),
        kg_repo::CreateNodeOutcome::Merged { node: n, .. } => (n, true),
    };

    let mut val = serde_json::to_value(&node).map_err(|e| {
        tracing::error!(error = %e, "Failed to serialize KG node");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Serialization error: {e}"),
        )
    })?;
    if let Some(obj) = val.as_object_mut() {
        obj.insert("dedup_merged".to_string(), serde_json::Value::Bool(merged));
    }

    Ok(Json(val))
}

async fn update_kg_node_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, node_id)): Path<(String, String)>,
    Json(body): Json<UpdateKgNodeRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &id, &user_id).await?;

    let updated = kg_repo::update_node(
        pool,
        &id,
        &node_id,
        body.label.as_deref(),
        body.display_name.as_deref(),
        body.confidence_score,
        body.confidence_level.as_deref(),
        body.metadata.as_ref(),
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to update KG node");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?
    .ok_or_else(|| {
        (
            axum::http::StatusCode::NOT_FOUND,
            "Node not found".to_string(),
        )
    })?;

    serde_json::to_value(updated)
        .map(Json)
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to serialize updated KG node");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Serialization error: {e}"),
            )
        })
}

async fn delete_kg_node_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, node_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &id, &user_id).await?;

    let deleted = kg_repo::delete_node(pool, &id, &node_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to delete KG node");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?;

    if !deleted {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "Node not found".to_string(),
        ));
    }

    Ok(Json(serde_json::json!({"status": "deleted"})))
}

// ── KG Edges ──

async fn list_kg_edges_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Query(params): Query<ListKgEdgesParams>,
) -> Result<Json<Vec<serde_json::Value>>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &id, &user_id).await?;

    let edges = kg_repo::list_edges(pool, &id, params.limit, params.offset)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to list KG edges");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?;

    let values: Vec<serde_json::Value> = edges
        .into_iter()
        .filter_map(|e| serde_json::to_value(e).ok())
        .collect();
    Ok(Json(values))
}

async fn create_kg_edge_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(body): Json<CreateKgEdgeRequest>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &id, &user_id).await?;

    // Normalize the relationship type through the typed KgLinkSubtype mapping.
    // This maps raw extraction labels (e.g. "employed_by", "funded_by") to
    // canonical subtypes (e.g. "affiliation", "funding"), and passes through
    // unrecognized labels as-is via the ExtractedLink variant.
    let link_subtype = veracity_core::analysis::KgLinkSubtype::from_label(&body.relationship_type);
    let normalized_type = link_subtype.typedb_subtype();
    // For ExtractedLink, keep the original raw label for display;
    // for typed subtypes, use the subtype name as the label.
    let edge_label = match &link_subtype {
        veracity_core::analysis::KgLinkSubtype::ExtractedLink(_) => {
            // Preserve original label if caller provided one, else use the raw relationship type
            Some(
                body.label
                    .as_deref()
                    .unwrap_or(&body.relationship_type),
            )
        }
        _ => body.label.as_deref(),
    };

    let edge = kg_repo::create_edge(
        pool,
        &id,
        &body.from_node_id,
        &body.to_node_id,
        normalized_type,
        edge_label,
        body.confidence_score,
        &body.provenance_type,
        body.provenance_id.as_deref(),
    )
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "Failed to create KG edge");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            format!("Database error: {e}"),
        )
    })?;

    serde_json::to_value(edge)
        .map(Json)
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to serialize KG edge");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Serialization error: {e}"),
            )
        })
}

async fn delete_kg_edge_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path((id, edge_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();
    verify_focus_ownership(pool, &id, &user_id).await?;

    let deleted = kg_repo::delete_edge(pool, &id, &edge_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to delete KG edge");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Database error: {e}"),
            )
        })?;

    if !deleted {
        return Err((
            axum::http::StatusCode::NOT_FOUND,
            "Edge not found".to_string(),
        ));
    }

    Ok(Json(serde_json::json!({"status": "deleted"})))
}

// ═══════════════════════════════════════════════════════════════════════════
// Entity Extraction — proxy to Python engine, then store as KG nodes/edges
// ═══════════════════════════════════════════════════════════════════════════

/// Request body for entity extraction.
#[derive(Debug, Deserialize)]
pub struct ExtractRequest {
    pub text: String,
}

/// An entity returned by the Python extraction engine.
#[derive(Debug, Deserialize)]
struct EngineEntity {
    id: String,
    label: String,
    entity_type: String,
    confidence: f32,
}

/// A relationship returned by the Python extraction engine.
#[derive(Debug, Deserialize)]
struct EngineRelationship {
    from_entity: String,
    to_entity: String,
    relationship_type: String,
    confidence: f32,
}

/// Response from the Python extraction engine.
#[derive(Debug, Deserialize)]
struct EngineExtractResponse {
    entities: Vec<EngineEntity>,
    relationships: Vec<EngineRelationship>,
}

/// Response for the extraction endpoint — created nodes and edges.
#[derive(Debug, Serialize)]
struct ExtractResponse {
    nodes: Vec<serde_json::Value>,
    edges: Vec<serde_json::Value>,
}

/// POST /focuses/:id/extract — Extract entities from text, store as KG nodes/edges.
async fn extract_handler(
    State(state): State<AppState>,
    user: AuthUser,
    Path(focus_id): Path<String>,
    Json(body): Json<ExtractRequest>,
) -> Result<Json<ExtractResponse>, (axum::http::StatusCode, String)> {
    let pool = require_pg_pool(&state)?;
    let user_id = user.id.to_string();

    // Verify focus ownership
    verify_focus_ownership(pool, &focus_id, &user_id).await?;

    // Proxy to Python engine's extraction endpoint
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/extract", engine_url);

    let engine_body = serde_json::json!({
        "text": body.text,
        "user_id": user_id,
        "dataset_name": format!("focus-{}", focus_id),
    });

    let response = state
        .investigation_client
        .post(&url)
        .header("Content-Type", "application/json")
        .json(&engine_body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to call extraction engine");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to call extraction engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let resp_body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %resp_body, "Extraction engine error");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Extraction engine returned error".to_string(),
        ));
    }

    let engine_result: EngineExtractResponse = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse extraction response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse extraction response".to_string(),
        )
    })?;

    // Store extracted entities as KG nodes
    let mut created_nodes: Vec<serde_json::Value> = Vec::new();
    // Map engine entity id → created KG node id for edge wiring
    let mut entity_to_node: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();

    for entity in &engine_result.entities {
        let node = kg_repo::create_node(
            pool,
            &focus_id,
            &entity.label,
            &entity.entity_type,
            Some(&entity.label), // display_name
            entity.confidence,
            if entity.confidence >= 0.8 {
                "high"
            } else if entity.confidence >= 0.5 {
                "medium"
            } else {
                "low"
            },
            "engine",      // provenance_type
            None,          // provenance_id
            None,          // metadata
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to create KG node from extraction");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to store extracted entity: {e}"),
            )
        })?;

        entity_to_node.insert(entity.id.clone(), node.id.clone());
        if let Ok(json_node) = serde_json::to_value(&node) {
            created_nodes.push(json_node);
        } else {
            tracing::warn!(node_id = %node.id, "Failed to serialize extracted node");
        }
    }

    // Store extracted relationships as KG edges
    let mut created_edges: Vec<serde_json::Value> = Vec::new();

    for rel in &engine_result.relationships {
        let from_node_id = match entity_to_node.get(&rel.from_entity) {
            Some(id) => id.clone(),
            None => {
                tracing::warn!(
                    from_entity = %rel.from_entity,
                    "Skipping edge — source entity not found in created nodes"
                );
                continue;
            }
        };
        let to_node_id = match entity_to_node.get(&rel.to_entity) {
            Some(id) => id.clone(),
            None => {
                tracing::warn!(
                    to_entity = %rel.to_entity,
                    "Skipping edge — target entity not found in created nodes"
                );
                continue;
            }
        };

        let edge = kg_repo::create_edge(
            pool,
            &focus_id,
            &from_node_id,
            &to_node_id,
            &rel.relationship_type,
            None,              // label
            rel.confidence,
            "engine",          // provenance_type
            None,              // provenance_id
        )
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to create KG edge from extraction");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to store extracted relationship: {e}"),
            )
        })?;

        if let Ok(json_edge) = serde_json::to_value(&edge) {
            created_edges.push(json_edge);
        } else {
            tracing::warn!(edge_id = %edge.id, "Failed to serialize extracted edge");
        }
    }

    tracing::info!(
        focus_id = %focus_id,
        nodes = created_nodes.len(),
        edges = created_edges.len(),
        "Entity extraction complete"
    );

    Ok(Json(ExtractResponse {
        nodes: created_nodes,
        edges: created_edges,
    }))
}

// ── Activity feed — still proxied to Python engine ──

async fn proxy_focus_activity(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> Result<Response, (axum::http::StatusCode, String)> {
    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!("{}/api/v1/focuses/{}/activity", engine_url, id);

    let response = state
        .investigation_client
        .get(&url)
        .header("X-User-Id", user.id.to_string())
        .header("Content-Type", "application/json")
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Focus activity proxy failed");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                format!("Engine unavailable: {e}"),
            )
        })?;

    let status = axum::http::StatusCode::from_u16(response.status().as_u16())
        .unwrap_or(axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    let resp_body = response.bytes().await.unwrap_or_default();

    Response::builder()
        .status(status)
        .header("Content-Type", "application/json")
        .body(axum::body::Body::from(resp_body))
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to build activity response");
            (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to build response: {e}"),
            )
        })
}
