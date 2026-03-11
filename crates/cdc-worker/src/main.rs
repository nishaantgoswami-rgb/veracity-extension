//! CDC Worker entry point.

#![allow(unused_variables)]
#![allow(clippy::double_ended_iterator_last)]
#![allow(clippy::needless_borrow)]

use tokio::signal::unix::{signal, SignalKind};
use tracing_subscriber::EnvFilter;

mod config;
mod error;
mod transformer;

use config::CdcConfig;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .json()
        .init();

    let config = CdcConfig::from_env()?;

    let typedb_host = config.typedb_host.clone();
    let typedb_port = config.typedb_port;
    let database_url = config.database_url.clone();
    let redis_url = config.redis_url.clone();

    let pg_host = database_url
        .strip_prefix("postgres://")
        .or_else(|| database_url.strip_prefix("postgresql://"))
        .map(|s| s.split('@').last().unwrap_or(&s))
        .unwrap_or(&database_url)
        .split('/')
        .next()
        .unwrap_or("postgres");

    let redis_host = redis_url
        .strip_prefix("redis://")
        .map(|s| s.split('@').last().unwrap_or(s))
        .unwrap_or(&redis_url)
        .split('/')
        .next()
        .unwrap_or("redis");

    let pg_pool = sqlx::PgPool::connect(&database_url).await?;
    let redis_client = redis::Client::open(redis_url.as_str())?;
    let typedb_pool = veracity_typedb::TypeDbPool::connect(&config.into_typedb_config()).await?;

    tracing::info!(
        "CDC worker started: pg={}, redis={}, typedb={}:{}",
        pg_host,
        redis_host,
        typedb_host,
        typedb_port
    );

    // TODO: spawn publisher, consumer, health monitor, backfill scanner (Block 3b-3f)

    let mut sigterm = signal(SignalKind::terminate())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => { tracing::info!("SIGINT received"); }
        _ = sigterm.recv() => { tracing::info!("SIGTERM received"); }
    }

    tracing::info!("CDC worker shutting down");

    Ok(())
}
