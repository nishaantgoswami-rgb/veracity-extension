//! Graph event types, SSE streaming handler, polling fallback, and event publishing.
//!
//! Events are published to Redis pub/sub channels after every graph write operation
//! and consumed by connected SSE clients in real time.

use std::convert::Infallible;
use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Json, Response,
    },
};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};

use super::{pg_queries, RedisCache};
use crate::auth::AuthUser;
use crate::AppState;

/// Events emitted on the graph event stream.
///
/// Serialized as JSON and published to Redis pub/sub channels.
/// The `event` tag selects the SSE event-type name sent to clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum GraphEvent {
    /// A new evidence entity was added to a workspace.
    EvidenceAdded {
        workspace_id: String,
        entity_id: String,
        entity_type: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    /// An evidence entity transitioned between lifecycle states.
    EvidenceStateChanged {
        workspace_id: String,
        entity_id: String,
        from: String,
        to: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    /// A working theory was created, updated, or deleted.
    TheoryUpdated {
        workspace_id: String,
        theory_id: String,
        /// One of: `"created"`, `"updated"`, `"deleted"`
        change: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    /// A background inference job completed.
    InferenceComplete {
        job_id: String,
        pattern: String,
        /// One of: `"success"`, `"error"`
        status: String,
        at: chrono::DateTime<chrono::Utc>,
    },
    /// Periodic CDC sync heartbeat emitted on SSE connection and by background workers.
    GraphSync {
        workspace_id: String,
        lag_ms: u64,
        pending_events: u64,
    },
}

impl GraphEvent {
    /// Returns the SSE `event:` type name for this variant.
    fn sse_event_type(&self) -> &'static str {
        match self {
            Self::EvidenceAdded { .. } => "evidence-added",
            Self::EvidenceStateChanged { .. } => "evidence-state-changed",
            Self::TheoryUpdated { .. } => "theory-updated",
            Self::InferenceComplete { .. } => "inference-complete",
            Self::GraphSync { .. } => "graph-sync",
        }
    }
}

/// Publish a graph event to the user-scoped Redis pub/sub channel.
///
/// Channel pattern: `graph:events:{user_id}:{workspace_id}`
pub async fn publish_graph_event(
    cache: &RedisCache,
    user_id: &str,
    workspace_id: &str,
    event: &GraphEvent,
) -> Result<(), String> {
    let channel = format!("graph:events:{}:{}", user_id, workspace_id);
    let payload = serde_json::to_string(event).map_err(|e| e.to_string())?;
    cache.publish(&channel, &payload).await
}

/// SSE endpoint for real-time graph event streaming (`GET /api/graph/events`).
///
/// Validates workspace ownership before opening the Redis subscription.
/// Emits a `graph-sync` event immediately on connection, then streams further
/// events from the Redis pub/sub channel.
///
/// Returns HTTP 403 if the workspace does not belong to `auth.user_id`.
/// Returns HTTP 503 if the query router is unavailable (TypeDB not connected).
pub async fn graph_events_sse(
    State(state): State<AppState>,
    Query(params): Query<super::types::EventStreamParams>,
    auth: AuthUser,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, (StatusCode, String)> {
    let qr = state.query_router.as_ref().ok_or_else(|| {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Query router unavailable — TypeDB not connected".to_string(),
        )
    })?;

    // Validate workspace ownership before entering the stream.
    pg_queries::fetch_workspace_meta(&qr.pg, &params.workspace_id, &auth.id.to_string())
        .await
        .map_err(|_| {
            (
                StatusCode::FORBIDDEN,
                "Workspace not found or access denied".to_string(),
            )
        })?;

    let channel = format!("graph:events:{}:{}", auth.id, params.workspace_id);
    let mut sub = qr.cache.subscribe(&channel).await;
    let lag_ms = qr.cache.get_cdc_lag().await;
    let workspace_id = params.workspace_id.clone();

    let stream = async_stream::stream! {
        // Emit an initial graph-sync so the client knows the connection is live.
        let sync_event = GraphEvent::GraphSync {
            workspace_id: workspace_id.clone(),
            lag_ms,
            pending_events: 0,
        };
        if let Ok(json) = serde_json::to_string(&sync_event) {
            yield Ok(Event::default().event("graph-sync").data(json));
        }

        while let Some(msg) = sub.next_message().await {
            match serde_json::from_str::<GraphEvent>(&msg) {
                Ok(event) => {
                    let event_type = event.sse_event_type();
                    if let Ok(json) = serde_json::to_string(&event) {
                        yield Ok(Event::default().event(event_type).data(json));
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, "Failed to deserialize graph event from Redis");
                }
            }
        }
    };

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(30))))
}

/// Polling fallback for clients that cannot use SSE (`GET /api/graph/snapshot/{workspace_id}`).
///
/// Returns the current workspace graph snapshot as JSON.
/// Supports conditional GET via `If-None-Match` / ETag for efficient polling:
/// - HTTP 304 if the ETag matches (no changes since last poll)
/// - HTTP 200 with body if data may have changed
pub async fn graph_snapshot(
    State(state): State<AppState>,
    Path(workspace_id): Path<String>,
    headers: HeaderMap,
    auth: AuthUser,
) -> Response {
    let qr = match state.query_router.as_ref() {
        Some(qr) => qr,
        None => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                "Query router unavailable — TypeDB not connected",
            )
                .into_response();
        }
    };

    // Validate workspace ownership.
    if pg_queries::fetch_workspace_meta(&qr.pg, &workspace_id, &auth.id.to_string())
        .await
        .is_err()
    {
        return (
            StatusCode::FORBIDDEN,
            "Workspace not found or access denied",
        )
            .into_response();
    }

    // Derive ETag from CDC lag + workspace_id.
    // Changes in CDC lag indicate graph updates have propagated.
    let lag_ms = qr.cache.get_cdc_lag().await;
    let etag = format!("\"{}:{}\"", workspace_id, lag_ms);

    // Conditional GET: return 304 if nothing has changed.
    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        if inm == etag {
            return StatusCode::NOT_MODIFIED.into_response();
        }
    }

    // Fetch workspace evidence for the snapshot payload.
    let req = super::types::QueryRequest::WorkspaceEvidence {
        workspace_id: workspace_id.clone(),
        user_id: auth.id.to_string(),
    };

    match qr.dispatch(req).await {
        Ok(envelope) => ([(header::ETAG, etag)], Json(envelope)).into_response(),
        Err(e) => (e.http_status(), e.to_string()).into_response(),
    }
}
