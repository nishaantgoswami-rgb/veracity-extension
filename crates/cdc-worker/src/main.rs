//! CDC Worker entry point.

#![allow(unused_variables)]
#![allow(clippy::double_ended_iterator_last)]
#![allow(clippy::needless_borrow)]

use std::sync::Arc;

use tokio::signal::unix::{signal, SignalKind};
use tokio::sync::RwLock;
use tracing_subscriber::EnvFilter;

mod backfill;
mod config;
mod consumer;
mod dlq;
mod error;
mod health;
mod retry;
mod staging;
mod sync_checkpoint;
mod transformer;

use backfill::BackfillScanner;
use config::CdcConfig;
use dlq::DlqManager;
use health::HealthMonitor;
use staging::StagingPublisher;
use transformer::CdcTransformer;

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
        .map(|s| s.split('@').next_back().unwrap_or(s))
        .unwrap_or(&database_url)
        .split('/')
        .next()
        .unwrap_or("postgres");

    let redis_host = redis_url
        .strip_prefix("redis://")
        .map(|s| s.split('@').next_back().unwrap_or(s))
        .unwrap_or(&redis_url)
        .split('/')
        .next()
        .unwrap_or("redis");

    let pg_pool = sqlx::PgPool::connect(&database_url).await?;
    let redis_client = redis::Client::open(redis_url.as_str())?;
    let redis_conn = redis_client.get_multiplexed_async_connection().await?;
    let typedb_pool =
        veracity_typedb::TypeDbPool::connect(&config.clone().into_typedb_config()).await?;

    let dlq_manager = Arc::new(DlqManager::new(pg_pool.clone(), config.consumer_id.clone()));

    let publisher = StagingPublisher::new(pg_pool.clone(), redis_client.clone(), config.clone());
    let publisher_handle = tokio::spawn(async move {
        if let Err(e) = publisher.run().await {
            tracing::error!("Staging publisher error: {}", e);
        }
    });

    let transformer = Arc::new(CdcTransformer::new(pg_pool.clone()));

    let redis_conn_arc = Arc::new(RwLock::new(redis_conn));

    let consumer = consumer::StreamConsumer::new(
        redis_conn_arc.clone(),
        config.clone(),
        transformer,
        dlq_manager.clone(),
        Arc::new(typedb_pool),
    );

    consumer.initialize().await?;

    // Trigger backfill if enabled
    if config.backfill_enabled {
        tracing::info!("CDC_BACKFILL_ENABLED=true, starting backfill");
        let backfill_scanner =
            BackfillScanner::new(pg_pool.clone(), redis_conn_arc.clone(), config.clone());

        // Run backfill in background
        let backfill_handle = tokio::spawn(async move {
            if let Err(e) = backfill_scanner.run_full_backfill().await {
                tracing::error!("Backfill failed: {}", e);
            } else {
                tracing::info!("Backfill completed successfully");
            }
        });

        // Wait for backfill to complete before starting consumer
        match tokio::time::timeout(std::time::Duration::from_secs(3600), backfill_handle).await {
            Ok(Ok(_)) => tracing::info!("Backfill completed, starting consumer"),
            Ok(Err(e)) => tracing::error!("Backfill task error: {}", e),
            Err(_) => tracing::warn!("Backfill timed out after 1 hour, continuing anyway"),
        }
    }

    let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);

    let consumer_handle = tokio::spawn(async move {
        if let Err(e) = consumer.run(shutdown_rx).await {
            tracing::error!("Consumer error: {}", e);
        }
    });

    let health_monitor = HealthMonitor::new(
        pg_pool.clone(),
        dlq_manager.clone(),
        config.clone(),
        redis_conn_arc.clone(),
    );
    let health_handle = tokio::spawn(async move {
        if let Err(e) = health_monitor.start().await {
            tracing::error!("Health monitor error: {}", e);
        }
    });

    tracing::info!(
        "CDC worker started: pg={}, redis={}, typedb={}:{}",
        pg_host,
        redis_host,
        typedb_host,
        typedb_port
    );

    let mut sigterm = signal(SignalKind::terminate())?;
    tokio::select! {
        _ = tokio::signal::ctrl_c() => { tracing::info!("SIGINT received"); }
        _ = sigterm.recv() => { tracing::info!("SIGTERM received"); }
    }

    tracing::info!("CDC worker shutting down");

    let _ = shutdown_tx.send(true);

    tokio::time::sleep(std::time::Duration::from_secs(30)).await;

    consumer_handle.abort();
    publisher_handle.abort();
    health_handle.abort();

    let _ = consumer_handle.await;
    let _ = publisher_handle.await;
    let _ = health_handle.await;

    tracing::info!("CDC worker shutdown complete");

    Ok(())
}
