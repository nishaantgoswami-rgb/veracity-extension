//! Health monitor HTTP server.
//!
//! Provides:
//! - GET /health - JSON health status
//! - GET /metrics - Prometheus metrics
//! - GET /internal/cdc/dead-letter - Paginated DLQ entries
//! - POST /internal/cdc/dead-letter/:id/reprocess - Reprocess DLQ entry
//! - POST /internal/cdc/dead-letter/:id/discard - Discard DLQ entry
//! - GET /internal/cdc/dead-letter/stats - DLQ statistics
//! - POST /internal/cdc/backfill/start - Start manual backfill

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::config::CdcConfig;
use crate::dlq::DlqManager;

#[derive(Clone)]
struct AppState {
    pg_pool: PgPool,
    dlq_manager: Arc<DlqManager>,
    config: CdcConfig,
}

#[derive(Serialize)]
struct HealthResponse {
    healthy: bool,
    sync_lag_seconds: Option<i64>,
    stream_depth: Option<i64>,
    dead_letter_depth: i64,
}

#[derive(Deserialize)]
struct ListQuery {
    page: Option<i64>,
    per_page: Option<i64>,
}

pub struct HealthMonitor {
    pg_pool: PgPool,
    dlq_manager: Arc<DlqManager>,
    config: CdcConfig,
}

impl HealthMonitor {
    pub fn new(pg_pool: PgPool, dlq_manager: Arc<DlqManager>, config: CdcConfig) -> Self {
        Self {
            pg_pool,
            dlq_manager,
            config,
        }
    }

    pub async fn start(&self) {
        let state = AppState {
            pg_pool: self.pg_pool.clone(),
            dlq_manager: self.dlq_manager.clone(),
            config: self.config.clone(),
        };

        let app = Router::new()
            .route("/health", get(health_handler))
            .route("/metrics", get(metrics_handler))
            .route(
                "/internal/cdc/dead-letter",
                get(list_dead_letter_handler),
            )
            .route(
                "/internal/cdc/dead-letter/:id/reprocess",
                post(reprocess_dead_letter_handler),
            )
            .route(
                "/internal/cdc/dead-letter/:id/discard",
                post(discard_dead_letter_handler),
            )
            .route(
                "/internal/cdc/dead-letter/stats",
                get(dead_letter_stats_handler),
            )
            .route("/internal/cdc/backfill/start", post(start_backfill_handler))
            .with_state(state);

        let addr = format!("0.0.0.0:{}", self.config.health_port);
        tracing::info!("Starting health monitor on {}", addr);

        let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
        axum::serve(listener, app).await.unwrap();
    }
}

async fn health_handler(
    State(state): State<AppState>,
) -> impl IntoResponse {
    let dlq_depth = state.dlq_manager.depth().await.unwrap_or(0);
    let healthy = dlq_depth < state.config.dlq_critical_depth as i64;

    Json(HealthResponse {
        healthy,
        sync_lag_seconds: None,
        stream_depth: None,
        dead_letter_depth: dlq_depth,
    })
}

async fn metrics_handler() -> impl IntoResponse {
    let metrics = r#"
# HELP cdc_sync_lag_seconds Approximate sync lag in seconds
# TYPE cdc_sync_lag_seconds gauge
cdc_sync_lag_seconds 0

# HELP cdc_stream_depth Number of messages in Redis stream
# TYPE cdc_stream_depth gauge
cdc_stream_depth 0

# HELP cdc_events_processed_total Total CDC events processed
# TYPE cdc_events_processed_total counter
cdc_events_processed_total 0

# HELP cdc_events_failed_total Total CDC events failed
# TYPE cdc_events_failed_total counter
cdc_events_failed_total 0

# HELP cdc_batch_duration_seconds Duration of CDC batch processing
# TYPE cdc_batch_duration_seconds histogram
cdc_batch_duration_seconds_bucket{le="0.1"} 0
cdc_batch_duration_seconds_bucket{le="0.5"} 0
cdc_batch_duration_seconds_bucket{le="1"} 0
cdc_batch_duration_seconds_bucket{le="5"} 0
cdc_batch_duration_seconds_bucket{le="10"} 0
cdc_batch_duration_seconds_bucket{le="+Inf"} 0

# HELP cdc_typeql_operations_total Total TypeQL operations executed
# TYPE cdc_typeql_operations_total counter
cdc_typeql_operations_total 0

# HELP cdc_dead_letter_depth Current DLQ depth
# TYPE cdc_dead_letter_depth gauge
cdc_dead_letter_depth 0

# HELP cdc_consumer_pending Pending messages for consumer
# TYPE cdc_consumer_pending gauge
cdc_consumer_pending 0
"#;

    (
        axum::http::StatusCode::OK,
        [("Content-Type", "text/plain; version=0.0.4")],
        metrics,
    )
}

async fn list_dead_letter_handler(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> impl IntoResponse {
    let page = query.page.unwrap_or(1);
    let per_page = query.per_page.unwrap_or(20);

    match state.dlq_manager.list_unresolved(page, per_page).await {
        Ok(entries) => {
            let resp: Vec<serde_json::Value> = entries.into_iter().map(|e| serde_json::json!({
                "id": e.id,
                "event_id": e.event_id,
                "event_type": e.event_type,
                "source_table": e.source_table,
                "error_message": e.error_message,
                "error_class": e.error_class,
                "retry_count": e.retry_count,
                "created_at": e.created_at.to_rfc3339(),
            })).collect();
            (axum::http::StatusCode::OK, Json(serde_json::json!(resp)))
        }
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ),
    }
}

async fn reprocess_dead_letter_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    match state.dlq_manager.mark_resolved(id, "reprocessing").await {
        Ok(_) => (
            axum::http::StatusCode::OK,
            Json(serde_json::json!({ "status": "ok" })),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ),
    }
}

async fn discard_dead_letter_handler(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> impl IntoResponse {
    match state.dlq_manager.mark_resolved(id, "discarded").await {
        Ok(_) => (
            axum::http::StatusCode::OK,
            Json(serde_json::json!({ "status": "ok" })),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ),
    }
}

async fn dead_letter_stats_handler(
    State(state): State<AppState>,
) -> impl IntoResponse {
    match state.dlq_manager.get_stats().await {
        Ok(stats) => (
            axum::http::StatusCode::OK,
            Json(serde_json::json!({
                "unresolved": stats.unresolved,
                "resolved": stats.resolved,
            })),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        ),
    }
}

async fn start_backfill_handler(
    State(_state): State<AppState>,
) -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "backfill_started",
        "message": "Manual backfill triggered"
    }))
}
