//! Veracity API Server
//!
//! Main backend for the Veracity platform.
//! Endpoints:
//! - /auth/* - GoTrue proxy and auth provider metadata
//! - /subscriptions/* - Payment and subscription management
//! - /v1/search - Web search via SearXNG
//! - /v1/notes - Community Notes lookup
//! - /v1/stats - Community Notes statistics
//! - /api/* - Platform API (articles, feeds, analysis, etc.)

mod admin_auth;
mod auth;
mod community_db;
mod config;
mod error;
mod payment_db;
mod query_router;
mod rate_limiter;
mod routes;
mod search;
mod services;
mod sync_worker;

use std::path::PathBuf;
use std::sync::Arc;

use axum::http::{
    header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE},
    Method,
};
use axum::Router;
use clap::Parser;
use rate_limiter::RateLimiterState;
use tokio::net::TcpListener;
use tower_http::{
    compression::CompressionLayer,
    cors::{AllowOrigin, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::auth::JwtKeys;
use crate::community_db::Database as NotesDatabase;
use crate::config::Config;
use crate::payment_db::PaymentDb;
use crate::search::SearchService;
use crate::sync_worker::SyncWorker;

use veracity_core::storage::{
    ArticleRepository, ClaimRepository, EvidenceChainRepository, MediaRepository,
    MonitorRepository, ReadStateRepository, SubscriptionRepository, TopicRepository,
    WorkspaceRepository,
};
use veracity_service::{AppSettings, ServiceState};

/// CLI arguments.
#[derive(Parser, Debug)]
#[command(name = "veracity-api")]
#[command(about = "Veracity API server")]
struct Args {
    /// Run database migrations
    #[arg(long)]
    migrate: bool,

    /// Run a Community Notes sync before starting the server
    #[arg(long)]
    sync: bool,

    /// Only run Community Notes sync, don't start the server
    #[arg(long)]
    sync_only: bool,

    /// Specific date to sync (format: YYYY/MM/DD)
    #[arg(long)]
    sync_date: Option<String>,

    /// Enable background Community Notes sync every N hours (0 = disabled)
    #[arg(long, default_value = "0")]
    sync_interval_hours: u64,
}

/// Default settings file path.
const SETTINGS_FILE: &str = "data/settings.json";

/// Application state shared across handlers.
#[derive(Clone)]
pub struct AppState {
    pub payment_db: Arc<PaymentDb>,
    pub notes_db: Arc<NotesDatabase>,
    pub config: Arc<Config>,
    pub jwt_keys: Arc<JwtKeys>,
    pub http_client: reqwest::Client,
    pub search: Arc<SearchService>,
    pub rate_limiter: Arc<RateLimiterState>,
    pub sync_worker: Arc<SyncWorker>,
    pub service: Arc<ServiceState>,
    /// Knowledge-graph query router. `None` when TypeDB was unreachable at startup
    /// or when the database backend is not PostgreSQL (SQLite mode).
    pub query_router: Option<Arc<query_router::QueryRouter>>,
    /// Path to the settings JSON file for persistence.
    pub settings_path: PathBuf,
}

/// Load settings from a JSON file, returning web-appropriate defaults if the file doesn't exist.
fn load_settings(path: &std::path::Path) -> AppSettings {
    if path.exists() {
        match std::fs::read_to_string(path) {
            Ok(contents) => match serde_json::from_str(&contents) {
                Ok(settings) => {
                    tracing::info!(?path, "Loaded settings from disk");
                    return settings;
                }
                Err(e) => {
                    tracing::warn!(?path, error = %e, "Failed to parse settings, using defaults");
                }
            },
            Err(e) => {
                tracing::warn!(?path, error = %e, "Failed to read settings file");
            }
        }
    }
    // Web API defaults: no pre-selected provider (Ollama is desktop-only).
    // User must configure an LLM provider in Settings before chat works.
    AppSettings {
        llm_endpoint: String::new(),
        ..AppSettings::default()
    }
}

/// Save settings to a JSON file.
fn save_settings(settings: &AppSettings, path: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create dir: {e}"))?;
    }
    let contents =
        serde_json::to_string_pretty(settings).map_err(|e| format!("Serialize error: {e}"))?;
    std::fs::write(path, contents).map_err(|e| format!("Write error: {e}"))?;
    tracing::info!(?path, "Saved settings to disk");
    Ok(())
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

    // Initialize payment database (subscriptions, pricing)
    // PaymentDb is always SQLite regardless of the main DATABASE_URL.
    let payment_db_path =
        std::env::var("PAYMENT_DB_PATH").unwrap_or_else(|_| "data/payment.db".to_string());
    let payment_db_url = format!("sqlite://{payment_db_path}?mode=rwc");
    let payment_db = PaymentDb::connect(&payment_db_url).await?;

    if args.migrate {
        tracing::info!("Running payment database migrations...");
        payment_db.run_migrations().await?;
        tracing::info!("Payment migrations complete");
    }

    let payment_db = Arc::new(payment_db);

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

    // Initialize ServiceState — config-driven: PostgreSQL or SQLite
    let settings_file = std::env::var("SETTINGS_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(SETTINGS_FILE));
    let service = Arc::new(build_service_state(&config, &http_client, &settings_file).await?);
    tracing::info!(database_url = %config.database_url, "Service state initialized");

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

    // Run initial Community Notes sync if requested
    if args.sync_only {
        // Blocking sync for the --sync-only flag (used by operators / CI)
        tracing::info!("Running blocking Community Notes sync (sync-only mode)...");
        let date = match &args.sync_date {
            Some(d) => Some(d.as_str()),
            None => match sync_worker.find_latest_date().await {
                Ok(d) => Some(Box::leak(d.into_boxed_str()) as &str),
                Err(e) => {
                    tracing::error!(error = %e, "Failed to find latest data date");
                    None
                }
            },
        };
        if let Some(date) = date {
            sync_worker.sync(Some(date)).await?;
        }
        tracing::info!("Sync-only mode, exiting");
        return Ok(());
    }

    if args.sync {
        // Non-blocking: spawn sync as background task so the server starts immediately
        tracing::info!("Scheduling immediate Community Notes sync in background...");
        let sw = sync_worker.clone();
        let date_arg = args.sync_date.clone();
        tokio::spawn(async move {
            let date = match &date_arg {
                Some(d) => Some(d.as_str()),
                None => match sw.find_latest_date().await {
                    Ok(d) => Some(Box::leak(d.into_boxed_str()) as &str),
                    Err(e) => {
                        tracing::error!(error = %e, "Failed to find latest data date");
                        None
                    }
                },
            };
            if let Some(date) = date {
                match sw.sync(Some(date)).await {
                    Ok(stats) => tracing::info!(
                        processed = stats.notes_processed,
                        inserted = stats.notes_inserted,
                        "Background sync completed"
                    ),
                    Err(e) => tracing::error!(error = %e, "Background sync failed"),
                }
            }
        });
    }

    // Start background Community Notes sync if enabled
    if args.sync_interval_hours > 0 {
        tracing::info!(
            interval_hours = args.sync_interval_hours,
            "Starting background sync worker"
        );
        sync_worker::spawn_scheduled_sync(sync_worker.clone(), args.sync_interval_hours);
    }

    // Validate that dependent services are reachable (warnings only — server starts regardless).
    validate_dependencies(&config).await;

    // Initialize the Query Router (PG + TypeDB + Redis) with graceful fallback.
    // If TypeDB or Redis is unavailable, the server starts in PG-only mode.
    let query_router = init_query_router(&config).await;
    if query_router.is_some() {
        tracing::info!("Query router initialized (full mode)");
    } else {
        tracing::warn!("Query router unavailable — serving PG-only mode");
    }

    // Create application state
    let settings_path = std::env::var("SETTINGS_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(SETTINGS_FILE));
    let state = AppState {
        payment_db,
        notes_db,
        config: Arc::new(config.clone()),
        jwt_keys,
        http_client,
        search,
        rate_limiter,
        sync_worker,
        service,
        query_router,
        settings_path,
    };

    // Build CORS layer with restricted origins
    let cors_origins = config.cors_origins_list();
    tracing::info!(
        allowed_origins = ?cors_origins
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect::<Vec<_>>(),
        "CORS allowed origins"
    );
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(cors_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE, ACCEPT])
        .allow_credentials(true);

    // Build router
    let app = Router::new()
        .merge(routes::router(state.clone()))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state);

    // Start server
    let addr = format!("{}:{}", config.host, config.port);
    let listener = TcpListener::bind(&addr).await?;
    tracing::info!(address = %addr, "Server listening");

    axum::serve(listener, app).await?;

    Ok(())
}

/// Initialize the Query Router with graceful fallback to `None`.
///
/// Returns `None` (PG-only mode) if:
/// - The database URL is not PostgreSQL (SQLite backend detected)
/// - TypeDB or Redis are unreachable
/// - Any configuration error occurs
async fn init_query_router(config: &Config) -> Option<Arc<query_router::QueryRouter>> {
    let url = config.database_url.as_str();
    if !url.starts_with("postgres://") && !url.starts_with("postgresql://") {
        tracing::info!("SQLite backend detected — query router disabled");
        return None;
    }

    let redis_url =
        std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());

    let result: anyhow::Result<query_router::QueryRouter> = async {
        let pg_pool = sqlx::PgPool::connect(url)
            .await
            .map_err(|e| anyhow::anyhow!("PgPool connect failed: {}", e))?;

        let redis_client = redis::Client::open(redis_url.as_str())
            .map_err(|e| anyhow::anyhow!("Redis client open failed: {}", e))?;

        let typedb_config = veracity_typedb::TypeDbConfig::from_env();
        let typedb_pool = Arc::new(
            veracity_typedb::TypeDbPool::connect(&typedb_config)
                .await
                .map_err(|e| anyhow::anyhow!("TypeDB connect failed: {}", e))?,
        );

        let qr_config = query_router::QueryRouterConfig {
            typedb_read_timeout_ms: std::env::var("TYPEDB_READ_TIMEOUT_MS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(15_000),
            typedb_write_timeout_ms: std::env::var("TYPEDB_WRITE_TIMEOUT_MS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(5_000),
            pg_timeout_ms: std::env::var("PG_TIMEOUT_MS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(3_000),
            degraded_mode_pg_only: std::env::var("QUERY_ROUTER_PG_ONLY")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(false),
            ..Default::default()
        };

        query_router::QueryRouter::new(pg_pool, typedb_pool, redis_client, qr_config)
            .await
            .map_err(|e| anyhow::anyhow!("QueryRouter::new failed: {}", e))
    }
    .await;

    match result {
        Ok(qr) => Some(Arc::new(qr)),
        Err(e) => {
            tracing::warn!(error = %e, "Query router initialization failed — PG-only mode");
            None
        }
    }
}

/// Check that GoTrue and SearXNG are reachable before serving traffic.
///
/// This is advisory only — the server starts regardless of the results so
/// that the operator has time to bring up dependencies without a hard boot
/// loop.
async fn validate_dependencies(config: &Config) {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_default();

    // Check GoTrue
    let gotrue_health = format!("{}/health", config.gotrue_url.trim_end_matches('/'));
    match client.get(&gotrue_health).send().await {
        Ok(r) if r.status().is_success() => {
            tracing::info!(url = %gotrue_health, "GoTrue reachable");
        }
        Ok(r) => {
            tracing::warn!(
                url = %gotrue_health,
                status = %r.status(),
                "GoTrue unhealthy — auth may not work"
            );
        }
        Err(e) => {
            tracing::warn!(
                url = %gotrue_health,
                error = %e,
                "GoTrue unreachable — auth will not work"
            );
        }
    }

    // Check SearXNG (only if the URL is non-empty)
    let searxng_url = config.searxng_url.trim_end_matches('/');
    if !searxng_url.is_empty() {
        let searxng_health = format!("{}/healthz", searxng_url);
        match client.get(&searxng_health).send().await {
            Ok(r) if r.status().is_success() => {
                tracing::info!(url = %searxng_health, "SearXNG reachable");
            }
            Ok(r) => {
                tracing::warn!(
                    url = %searxng_health,
                    status = %r.status(),
                    "SearXNG unhealthy — web search will return empty results"
                );
            }
            Err(e) => {
                tracing::warn!(
                    url = %searxng_health,
                    error = %e,
                    "SearXNG unreachable — web search will return empty results"
                );
            }
        }
    }
}

/// Build a ServiceState backed by either PostgreSQL or SQLite,
/// depending on the `DATABASE_URL` format.
async fn build_service_state(
    config: &Config,
    http_client: &reqwest::Client,
    settings_path: &std::path::Path,
) -> anyhow::Result<ServiceState> {
    let url = config.database_url.as_str();

    if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        build_postgres_service(config, http_client, settings_path).await
    } else {
        build_sqlite_service(config, http_client, settings_path).await
    }
}

async fn build_postgres_service(
    config: &Config,
    http_client: &reqwest::Client,
    settings_path: &std::path::Path,
) -> anyhow::Result<ServiceState> {
    use veracity_core::storage::postgres::{
        PgArticleRepository, PgClaimRepository, PgEvidenceChainRepository, PgMediaRepository,
        PgMonitorRepository, PgPool, PgReadStateRepository, PgSubscriptionRepository,
        PgTopicRepository, PgWorkspaceRepository,
    };

    tracing::info!("Using PostgreSQL backend");

    let pool = PgPool::connect(&config.database_url)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to connect to PostgreSQL: {}", e))?;

    // Run schema migrations
    let schema_sql = include_str!("../../core/src/storage/postgres/schema.sql");
    sqlx::raw_sql(schema_sql)
        .execute(pool.pool())
        .await
        .map_err(|e| anyhow::anyhow!("Failed to run PostgreSQL schema migrations: {}", e))?;
    tracing::info!("PostgreSQL schema migrations applied");

    Ok(ServiceState {
        articles: Arc::new(PgArticleRepository::new(pool.clone())) as Arc<dyn ArticleRepository>,
        subscriptions: Arc::new(PgSubscriptionRepository::new(pool.clone()))
            as Arc<dyn SubscriptionRepository>,
        topics: Arc::new(PgTopicRepository::new(pool.clone())) as Arc<dyn TopicRepository>,
        media: Arc::new(PgMediaRepository::new(pool.clone())) as Arc<dyn MediaRepository>,
        claims: Arc::new(PgClaimRepository::new(pool.clone())) as Arc<dyn ClaimRepository>,
        evidence_chains: Arc::new(PgEvidenceChainRepository::new(pool.clone()))
            as Arc<dyn EvidenceChainRepository>,
        workspaces: Arc::new(PgWorkspaceRepository::new(pool.clone()))
            as Arc<dyn WorkspaceRepository>,
        read_state: Arc::new(PgReadStateRepository::new(pool.clone()))
            as Arc<dyn ReadStateRepository>,
        monitor: Arc::new(PgMonitorRepository::new(pool.clone())) as Arc<dyn MonitorRepository>,
        note_matcher: tokio::sync::RwLock::new(veracity_core::NoteMatcher::new()),
        http_client: http_client.clone(),
        cn_api_url: config.vcn_api_url.clone(),
        settings: tokio::sync::RwLock::new({
            let mut s = load_settings(settings_path);
            s.searxng_url = Some(config.searxng_url.clone());
            s
        }),
    })
}

async fn build_sqlite_service(
    config: &Config,
    http_client: &reqwest::Client,
    settings_path: &std::path::Path,
) -> anyhow::Result<ServiceState> {
    use veracity_core::storage::sqlite::{
        SqliteArticleRepository, SqliteClaimRepository, SqliteEvidenceChainRepository,
        SqliteMediaRepository, SqliteMonitorRepository, SqlitePool, SqliteReadStateRepository,
        SqliteSubscriptionRepository, SqliteTopicRepository, SqliteWorkspaceRepository,
    };

    tracing::info!("Using SQLite backend");

    let service_db_path = {
        let raw = config.database_url.as_str();
        let without_scheme = raw.strip_prefix("sqlite:").unwrap_or(raw);
        let path_str = without_scheme.split('?').next().unwrap_or(without_scheme);
        path_str.to_string()
    };
    let pool = SqlitePool::connect(std::path::Path::new(&service_db_path))
        .await
        .map_err(|e| anyhow::anyhow!("Failed to open SQLite pool: {}", e))?;

    Ok(ServiceState {
        articles: Arc::new(SqliteArticleRepository::new(pool.clone()))
            as Arc<dyn ArticleRepository>,
        subscriptions: Arc::new(SqliteSubscriptionRepository::new(pool.clone()))
            as Arc<dyn SubscriptionRepository>,
        topics: Arc::new(SqliteTopicRepository::new(pool.clone())) as Arc<dyn TopicRepository>,
        media: Arc::new(SqliteMediaRepository::new(pool.clone())) as Arc<dyn MediaRepository>,
        claims: Arc::new(SqliteClaimRepository::new(pool.clone())) as Arc<dyn ClaimRepository>,
        evidence_chains: Arc::new(SqliteEvidenceChainRepository::new(pool.clone()))
            as Arc<dyn EvidenceChainRepository>,
        workspaces: Arc::new(SqliteWorkspaceRepository::new(pool.clone()))
            as Arc<dyn WorkspaceRepository>,
        read_state: Arc::new(SqliteReadStateRepository::new(pool.clone()))
            as Arc<dyn ReadStateRepository>,
        monitor: Arc::new(SqliteMonitorRepository::new(pool.clone())) as Arc<dyn MonitorRepository>,
        note_matcher: tokio::sync::RwLock::new(veracity_core::NoteMatcher::new()),
        http_client: http_client.clone(),
        cn_api_url: config.vcn_api_url.clone(),
        settings: tokio::sync::RwLock::new({
            let mut s = load_settings(settings_path);
            s.searxng_url = Some(config.searxng_url.clone());
            s
        }),
    })
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("veracity_api=debug,tower_http=debug,info"));

    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(filter)
        .init();
}
