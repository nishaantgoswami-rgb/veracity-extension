//! CDC Worker entry point.

#![allow(unused_variables)]

use tracing_subscriber::EnvFilter;

mod config;
mod error;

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

    let pg_pool = sqlx::PgPool::connect(&database_url).await?;
    let redis_client = redis::Client::open(redis_url.as_str())?;
    let typedb_pool = veracity_typedb::TypeDbPool::connect(&config.into_typedb_config()).await?;

    tracing::info!(
        "CDC worker started: pg={}, redis={}, typedb={}:{}",
        database_url,
        redis_url,
        typedb_host,
        typedb_port
    );

    // TODO: spawn publisher, consumer, health monitor, backfill scanner (Block 3b-3f)

    tokio::select! {
        _ = tokio::signal::ctrl_c() => { tracing::info!("SIGINT received"); }
    }

    tracing::info!("CDC worker shutting down");

    Ok(())
}
