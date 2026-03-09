//! Veracity API Server
//!
//! Main backend for authentication, subscriptions, and sync.
//! Endpoints:
//! - /auth/* - OAuth and magic link authentication
//! - /users/* - User profile and settings
//! - /subscriptions/* - Payment and subscription management
//! - /sync/* - Cross-device data sync
//! - /v1/search - Web search via SearXNG
//! - /v1/notes - Community Notes lookup
//! - /v1/stats - Community Notes statistics
//! - /api/* - Platform API (articles, feeds, analysis, etc.)

mod admin_auth;
mod auth;
mod community_db;
mod config;
mod db;
mod error;
mod rate_limiter;
mod routes;
mod search;
mod services;
mod sync_worker;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use clap::Parser;
use rate_limiter::RateLimiterState;
use tokio::net::TcpListener;
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::auth::JwtKeys;
use crate::community_db::Database as NotesDatabase;
use crate::config::Config;
use crate::db::Database;
use crate::search::SearchService;
use crate::sync_worker::SyncWorker;

use veracity_core::storage::sqlite::{
    SqliteArticleRepository, SqliteClaimRepository, SqliteEvidenceChainRepository,
    SqliteMediaRepository, SqlitePool, SqliteReadStateRepository, SqliteSubscriptionRepository,
    SqliteTopicRepository, SqliteWorkspaceRepository,
};
use veracity_core::storage::{
    ArticleRepository, ClaimRepository, EvidenceChainRepository, MediaRepository,
    ReadStateRepository, SubscriptionRepository, TopicRepository, WorkspaceRepository,
};
use veracity_service::{AppSettings, ServiceState};

/// CLI arguments.
#[derive(Parser, Debug)]
#[command(name = "veracity-api")]
#[command(about = "Veracity API server - auth, subscriptions, sync")]
struct Args {
    /// Run database migrations
    #[arg(long)]
    migrate: bool,
}

/// Application state shared across handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub notes_db: Arc<NotesDatabase>,
    pub config: Arc<Config>,
    pub jwt_keys: Arc<JwtKeys>,
    pub http_client: reqwest::Client,
    pub search: Arc<SearchService>,
    pub rate_limiter: Arc<RateLimiterState>,
    pub sync_worker: Arc<SyncWorker>,
    pub service: Arc<ServiceState>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load .env if present
    dotenvy::dotenv().ok();

    // Initialize logging
    init_tracing();

    // Parse CLI arguments
    let args = Args::parse();

    tracing::info!("Starting Veracity API Server");

    // Load configuration
    let config = Config::from_env()?;
    tracing::info!(
        host = %config.host,
        port = config.port,
        "Configuration loaded"
    );

    // Initialize database
    let db = Database::connect(&config.database_url).await?;

    if args.migrate {
        tracing::info!("Running database migrations...");
        db.run_migrations().await?;
        tracing::info!("Migrations complete");
    }

    let db = Arc::new(db);

    // Initialize Community Notes database
    let notes_db_path = std::env::var("NOTES_DATABASE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/notes.db"));

    let notes_db = NotesDatabase::connect(&notes_db_path).await?;
    notes_db.run_migrations().await?;
    tracing::info!(path = %notes_db_path.display(), "Notes database initialized");

    let notes_db = Arc::new(notes_db);

    // Initialize JWT keys
    let jwt_keys = Arc::new(JwtKeys::new(&config.jwt_secret));

    // Create HTTP client for external requests
    let http_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;

    // Initialize service-layer SQLite pool and ServiceState
    let service_db_path = {
        let raw = config.database_url.as_str();
        // Strip "sqlite:" prefix and any query string suffix (e.g. "?mode=rwc")
        let without_scheme = raw.strip_prefix("sqlite:").unwrap_or(raw);
        let path_str = without_scheme.split('?').next().unwrap_or(without_scheme);
        path_str.to_string()
    };
    let service_pool = SqlitePool::connect(std::path::Path::new(&service_db_path)).await
        .map_err(|e| anyhow::anyhow!("Failed to open service SQLite pool: {}", e))?;

    let service = Arc::new(ServiceState {
        articles: Arc::new(SqliteArticleRepository::new(service_pool.clone())) as Arc<dyn ArticleRepository>,
        subscriptions: Arc::new(SqliteSubscriptionRepository::new(service_pool.clone())) as Arc<dyn SubscriptionRepository>,
        topics: Arc::new(SqliteTopicRepository::new(service_pool.clone())) as Arc<dyn TopicRepository>,
        media: Arc::new(SqliteMediaRepository::new(service_pool.clone())) as Arc<dyn MediaRepository>,
        claims: Arc::new(SqliteClaimRepository::new(service_pool.clone())) as Arc<dyn ClaimRepository>,
        evidence_chains: Arc::new(SqliteEvidenceChainRepository::new(service_pool.clone())) as Arc<dyn EvidenceChainRepository>,
        workspaces: Arc::new(SqliteWorkspaceRepository::new(service_pool.clone())) as Arc<dyn WorkspaceRepository>,
        read_state: Arc::new(SqliteReadStateRepository::new(service_pool.clone())) as Arc<dyn ReadStateRepository>,
        note_matcher: tokio::sync::RwLock::new(veracity_core::NoteMatcher::new()),
        http_client: http_client.clone(),
        cn_api_url: config.vcn_api_url.clone(),
        settings: tokio::sync::RwLock::new(AppSettings::default()),
    });
    tracing::info!(db_path = %service_db_path, "Service state initialized");

    // Create search service
    let search = Arc::new(SearchService::new(config.searxng_url.clone()));
    tracing::info!(searxng_url = %config.searxng_url, "Search service initialized");

    // Create rate limiter state
    let rate_limiter = Arc::new(RateLimiterState::new(&config));
    tracing::info!(
        free_limit = config.rate_limit_free,
        premium_limit = config.rate_limit_premium,
        "Rate limiter initialized"
    );

    // Create sync worker for Community Notes
    let sync_worker = Arc::new(SyncWorker::new(notes_db.clone()));
    tracing::info!("Sync worker initialized");

    // Create application state
    let state = AppState {
        db,
        notes_db,
        config: Arc::new(config.clone()),
        jwt_keys,
        http_client,
        search,
        rate_limiter,
        sync_worker,
        service,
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
        .unwrap_or_else(|_| EnvFilter::new("veracity_api=debug,tower_http=debug,info"));

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
}
