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

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use redis::AsyncCommands;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use tokio::sync::RwLock;

use crate::backfill::BackfillScanner;
use crate::config::CdcConfig;
use crate::dlq::DlqManager;

// Prometheus metrics counters (using atomics for simplicity)
static EVENTS_PROCESSED_TOTAL: AtomicU64 = AtomicU64::new(0);
static EVENTS_FAILED_TOTAL: AtomicU64 = AtomicU64::new(0);
static TYPEQL_OPERATIONS_TOTAL: AtomicU64 = AtomicU64::new(0);
static SYNC_LAG_SECONDS: AtomicU64 = AtomicU64::new(0);
static STREAM_DEPTH: AtomicU64 = AtomicU64::new(0);
static DLQ_DEPTH: AtomicU64 = AtomicU64::new(0);
static CONSUMER_PENDING: AtomicU64 = AtomicU64::new(0);

#[derive(Clone)]
struct AppState {
    pg_pool: PgPool,
    dlq_manager: Arc<DlqManager>,
    config: CdcConfig,
    redis_conn: Arc<RwLock<redis::aio::MultiplexedConnection>>,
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
    redis_conn: Arc<RwLock<redis::aio::MultiplexedConnection>>,
}

impl HealthMonitor {
    pub fn new(
        pg_pool: PgPool,
        dlq_manager: Arc<DlqManager>,
        config: CdcConfig,
        redis_conn: Arc<RwLock<redis::aio::MultiplexedConnection>>,
    ) -> Self {
        Self {
            pg_pool,
            dlq_manager,
            config,
            redis_conn,
        }
    }

    pub async fn start(&self) -> Result<(), Box<dyn std::error::Error>> {
        let state = AppState {
            pg_pool: self.pg_pool.clone(),
            dlq_manager: self.dlq_manager.clone(),
            config: self.config.clone(),
            redis_conn: self.redis_conn.clone(),
        };

        let app = Router::new()
            .route("/health", get(health_handler))
            .route("/metrics", get(metrics_handler))
            .route("/internal/cdc/dead-letter", get(list_dead_letter_handler))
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

        let listener = tokio::net::TcpListener::bind(&addr).await?;
        axum::serve(listener, app).await?;

        Ok(())
    }
}

/// Increment the events processed counter.
#[allow(dead_code)]
pub fn increment_events_processed() {
    EVENTS_PROCESSED_TOTAL.fetch_add(1, Ordering::Relaxed);
}

/// Increment the events failed counter.
#[allow(dead_code)]
pub fn increment_events_failed() {
    EVENTS_FAILED_TOTAL.fetch_add(1, Ordering::Relaxed);
}

/// Increment the TypeQL operations counter.
#[allow(dead_code)]
pub fn increment_typeql_operations() {
    TYPEQL_OPERATIONS_TOTAL.fetch_add(1, Ordering::Relaxed);
}

/// Update the sync lag gauge.
#[allow(dead_code)]
pub fn set_sync_lag(seconds: u64) {
    SYNC_LAG_SECONDS.store(seconds, Ordering::Relaxed);
}

/// Update the stream depth gauge.
pub fn set_stream_depth(depth: u64) {
    STREAM_DEPTH.store(depth, Ordering::Relaxed);
}

/// Update the DLQ depth gauge.
pub fn set_dlq_depth(depth: u64) {
    DLQ_DEPTH.store(depth, Ordering::Relaxed);
}

/// Update the consumer pending gauge.
#[allow(dead_code)]
pub fn set_consumer_pending(pending: u64) {
    CONSUMER_PENDING.store(pending, Ordering::Relaxed);
}

async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let dlq_depth = state.dlq_manager.depth().await.unwrap_or(0);
    set_dlq_depth(dlq_depth as u64);

    let healthy = dlq_depth < state.config.dlq_critical_depth as i64;

    // Try to get stream depth from Redis
    let stream_depth = try_get_stream_depth(&state).await;

    Json(HealthResponse {
        healthy,
        sync_lag_seconds: Some(SYNC_LAG_SECONDS.load(Ordering::Relaxed) as i64),
        stream_depth,
        dead_letter_depth: dlq_depth,
    })
}

async fn try_get_stream_depth(state: &AppState) -> Option<i64> {
    let mut redis = state.redis_conn.write().await;
    match redis.xlen(&state.config.redis_stream_key).await {
        Ok(depth) => {
            set_stream_depth(depth);
            Some(depth as i64)
        }
        Err(_) => None,
    }
}

async fn metrics_handler() -> impl IntoResponse {
    let processed = EVENTS_PROCESSED_TOTAL.load(Ordering::Relaxed);
    let failed = EVENTS_FAILED_TOTAL.load(Ordering::Relaxed);
    let typeql_ops = TYPEQL_OPERATIONS_TOTAL.load(Ordering::Relaxed);
    let sync_lag = SYNC_LAG_SECONDS.load(Ordering::Relaxed);
    let stream_depth = STREAM_DEPTH.load(Ordering::Relaxed);
    let dlq_depth = DLQ_DEPTH.load(Ordering::Relaxed);
    let consumer_pending = CONSUMER_PENDING.load(Ordering::Relaxed);

    let metrics = format!(
        r#"
# HELP cdc_sync_lag_seconds Approximate sync lag in seconds
# TYPE cdc_sync_lag_seconds gauge
cdc_sync_lag_seconds {}

# HELP cdc_stream_depth Number of messages in Redis stream
# TYPE cdc_stream_depth gauge
cdc_stream_depth {}

# HELP cdc_events_processed_total Total CDC events processed
# TYPE cdc_events_processed_total counter
cdc_events_processed_total {}

# HELP cdc_events_failed_total Total CDC events failed
# TYPE cdc_events_failed_total counter
cdc_events_failed_total {}

# HELP cdc_batch_duration_seconds Duration of CDC batch processing
# TYPE cdc_batch_duration_seconds histogram
cdc_batch_duration_seconds_bucket{{le="0.1"}} 0
cdc_batch_duration_seconds_bucket{{le="0.5"}} 0
cdc_batch_duration_seconds_bucket{{le="1"}} 0
cdc_batch_duration_seconds_bucket{{le="5"}} 0
cdc_batch_duration_seconds_bucket{{le="10"}} 0
cdc_batch_duration_seconds_bucket{{le="+Inf"}} 0

# HELP cdc_typeql_operations_total Total TypeQL operations executed
# TYPE cdc_typeql_operations_total counter
cdc_typeql_operations_total {}

# HELP cdc_dead_letter_depth Current DLQ depth
# TYPE cdc_dead_letter_depth gauge
cdc_dead_letter_depth {}

# HELP cdc_consumer_pending Pending messages for consumer
# TYPE cdc_consumer_pending gauge
cdc_consumer_pending {}
"#,
        sync_lag, stream_depth, processed, failed, typeql_ops, dlq_depth, consumer_pending
    );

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
            let resp: Vec<serde_json::Value> = entries
                .into_iter()
                .map(|e| {
                    serde_json::json!({
                        "id": e.id,
                        "event_id": e.event_id,
                        "event_type": e.event_type,
                        "source_table": e.source_table,
                        "error_message": e.error_message,
                        "error_class": e.error_class,
                        "retry_count": e.retry_count,
                        "created_at": e.created_at.to_rfc3339(),
                    })
                })
                .collect();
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

async fn dead_letter_stats_handler(State(state): State<AppState>) -> impl IntoResponse {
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

async fn start_backfill_handler(State(state): State<AppState>) -> impl IntoResponse {
    // Start backfill in the background
    let pg_pool = state.pg_pool.clone();
    let redis_conn = state.redis_conn.clone();
    let config = state.config.clone();

    tokio::spawn(async move {
        let scanner = BackfillScanner::new(pg_pool, redis_conn, config);
        match scanner.run_full_backfill().await {
            Ok(_) => {
                tracing::info!("Manual backfill completed successfully");
            }
            Err(e) => {
                tracing::error!("Manual backfill failed: {}", e);
            }
        }
    });

    Json(serde_json::json!({
        "status": "backfill_started",
        "message": "Manual backfill triggered"
    }))
}
