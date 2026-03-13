//! Health check endpoints.

use axum::{extract::State, routing::get, Json, Router};
use serde::Serialize;

use crate::AppState;

/// Health check response.
#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
}

/// GET /health — Basic liveness check.
async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "healthy",
        version: env!("CARGO_PKG_VERSION"),
    })
}

/// GET /health/graph — Structured health report for the graph subsystem.
///
/// Returns per-subsystem health (PG, TypeDB, Redis, CDC) and the current
/// operation mode. If the query router was not initialized (TypeDB unavailable
/// at startup), returns a static `pg_only` status.
async fn health_graph(State(state): State<AppState>) -> Json<serde_json::Value> {
    match state.query_router.as_ref() {
        Some(qr) => {
            let report = qr.health_check().await;
            Json(
                serde_json::to_value(&report)
                    .unwrap_or_else(|e| serde_json::json!({ "error": e.to_string() })),
            )
        }
        None => Json(serde_json::json!({
            "pg":     { "healthy": true,  "latency_ms": 0 },
            "typedb": { "healthy": false, "latency_ms": 0 },
            "redis":  { "healthy": false, "latency_ms": 0 },
            "cdc":    { "lag_ms": 0, "consumer_status": "unavailable", "pending_events": 0 },
            "mode":   "pg_only"
        })),
    }
}

/// Build health routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health))
        .route("/health/graph", get(health_graph))
}
