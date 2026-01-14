//! Veracity API Server
//!
//! Main backend for authentication, subscriptions, and sync.
//! Endpoints:
//! - /auth/* - OAuth and magic link authentication
//! - /users/* - User profile and settings
//! - /subscriptions/* - Payment and subscription management
//! - /sync/* - Cross-device data sync
//! - /proxy/* - VCN and LLM proxy for clients

mod auth;
mod config;
mod db;
mod error;
mod routes;
mod services;

use std::sync::Arc;

use axum::Router;
use clap::Parser;
use tokio::net::TcpListener;
use tower_http::{
    compression::CompressionLayer,
    cors::{Any, CorsLayer},
    trace::TraceLayer,
};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

use crate::auth::JwtKeys;
use crate::config::Config;
use crate::db::Database;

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
    pub config: Arc<Config>,
    pub jwt_keys: Arc<JwtKeys>,
    pub http_client: reqwest::Client,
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

    // Initialize JWT keys
    let jwt_keys = Arc::new(JwtKeys::new(&config.jwt_secret));

    // Create HTTP client for external requests
    let http_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;

    // Create application state
    let state = AppState {
        db,
        config: Arc::new(config.clone()),
        jwt_keys,
        http_client,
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
