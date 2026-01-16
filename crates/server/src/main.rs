//! Veracity Community Notes API Server
//!
//! A lightweight API service for looking up X Community Notes by URL.
//! Designed to be deployed on a single VPS with SQLite backend.

mod auth;
mod config;
mod db;
mod error;
mod routes;
mod search;
mod sync;
pub mod tiers;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use clap::Parser;
use tokio::net::TcpListener;
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::auth::{RateLimitConfig, RateLimiter};
use crate::config::Config;
use crate::db::Database;
use crate::search::SearchService;
use crate::sync::SyncWorker;

/// CLI arguments.
#[derive(Parser, Debug)]
#[command(name = "veracity-server")]
#[command(about = "Community Notes API service for Veracity")]
struct Args {
    /// Run a sync before starting the server
    #[arg(long)]
    sync: bool,

    /// Only run sync, don't start the server
    #[arg(long)]
    sync_only: bool,

    /// Specific date to sync (format: YYYY/MM/DD)
    #[arg(long)]
    sync_date: Option<String>,

    /// Enable background sync every N hours (0 = disabled)
    #[arg(long, default_value = "0")]
    sync_interval_hours: u64,
}

/// Application state shared across handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub config: Arc<Config>,
    pub sync_worker: Arc<SyncWorker>,
    pub rate_limiter: Arc<RateLimiter>,
    pub search: Arc<SearchService>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env if present
    dotenvy::dotenv().ok();

    // Initialize logging
    init_tracing();

    // Parse CLI arguments
    let args = Args::parse();

    tracing::info!("Starting Veracity Community Notes API Server");

    // Load configuration
    let config = Config::from_env()?;
    tracing::info!(
        host = %config.host,
        port = config.port,
        db_path = %config.database_path.display(),
        "Configuration loaded"
    );

    // Initialize database
    let db = Database::connect(&config.database_path).await?;
    db.run_migrations().await?;
    tracing::info!("Database initialized");

    let db = Arc::new(db);

    // Create sync worker
    let sync_worker = Arc::new(SyncWorker::new(db.clone()));

    // Run initial sync if requested
    if args.sync || args.sync_only {
        tracing::info!("Running initial sync...");

        let date = match &args.sync_date {
            Some(d) => Some(d.as_str()),
            None => {
                // Find latest available date
                match sync_worker.find_latest_date().await {
                    Ok(d) => {
                        tracing::info!(date = %d, "Found latest available data");
                        // Leak the string to get a static reference (acceptable for one-time use)
                        Some(Box::leak(d.into_boxed_str()) as &str)
                    }
                    Err(e) => {
                        tracing::error!(error = %e, "Failed to find latest data date");
                        None
                    }
                }
            }
        };

        if let Some(date) = date {
            match sync_worker.sync(Some(date)).await {
                Ok(stats) => {
                    tracing::info!(
                        processed = stats.notes_processed,
                        inserted = stats.notes_inserted,
                        errors = stats.errors,
                        duration = format!("{:.2}s", stats.duration_secs),
                        "Initial sync completed"
                    );
                }
                Err(e) => {
                    tracing::error!(error = %e, "Initial sync failed");
                    if args.sync_only {
                        return Err(e);
                    }
                }
            }
        }

        if args.sync_only {
            tracing::info!("Sync-only mode, exiting");
            return Ok(());
        }
    }

    // Start background sync if enabled
    if args.sync_interval_hours > 0 {
        tracing::info!(
            interval_hours = args.sync_interval_hours,
            "Starting background sync worker"
        );
        sync::spawn_scheduled_sync(sync_worker.clone(), args.sync_interval_hours);
    }

    // Create rate limiter
    let rate_limiter = Arc::new(RateLimiter::new(RateLimitConfig {
        free_requests_per_window: config.rate_limit_free,
        premium_requests_per_window: config.rate_limit_premium,
        window_duration: Duration::from_secs(3600), // 1 hour
    }));

    // Spawn rate limiter cleanup task
    auth::spawn_cleanup_task(rate_limiter.clone());

    // Create search service
    let search = Arc::new(SearchService::new(config.searxng_url.clone()));
    tracing::info!(searxng_url = %config.searxng_url, "Search service initialized");

    // Create application state
    let state = AppState {
        db,
        config: Arc::new(config.clone()),
        sync_worker,
        rate_limiter,
        search,
    };

    // Build router
    let app = Router::new()
        .merge(routes::router(state.clone()))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state);

    // Start server
    let addr = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&addr).await?;
    tracing::info!(address = %addr, "Server listening");

    axum::serve(listener, app).await?;

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("veracity_server=debug,tower_http=debug,info"));

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
}
