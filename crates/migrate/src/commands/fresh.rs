//! Fresh command handler.

use typedb_driver::{Credentials, DriverOptions, TypeDBDriver};

use crate::config::MigrateConfig;
use crate::error::{MigrateError, Result};
use crate::tracker::Tracker;
use crate::typedb_ops;

/// Apply the full canonical schema to an empty database.
pub async fn run(config: &MigrateConfig, force: bool) -> Result<()> {
    tracing::info!("Starting fresh schema apply");

    // Create a driver to check if database exists
    let address = format!(
        "{}:{}",
        config.typedb_host.split(':').next().unwrap_or("localhost"),
        config
            .typedb_host
            .split(':')
            .nth(1)
            .and_then(|p| p.parse().ok())
            .unwrap_or(1729)
    );
    let credentials = Credentials::new(&config.typedb_username, &config.typedb_password);
    let driver_options = DriverOptions::new(false, None).map_err(|e| {
        MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
    })?;

    let driver = TypeDBDriver::new(&address, credentials, driver_options)
        .await
        .map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
        })?;

    // Check if database exists
    let db_exists = driver
        .databases()
        .contains(&config.typedb_database)
        .await
        .map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
        })?;

    // If database doesn't exist, create it
    if !db_exists {
        tracing::info!("Creating new database: {}", config.typedb_database);
        driver
            .databases()
            .create(&config.typedb_database)
            .await
            .map_err(|e| {
                MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
            })?;
    }

    // Now connect to the database using the pool
    let typedb_config = config.make_typedb_config(None);
    let pool = veracity_typedb::TypeDbPool::connect(&typedb_config)
        .await
        .map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
        })?;

    // Check if database is empty (only if it existed before)
    if db_exists {
        match typedb_ops::is_database_empty(&pool).await {
            Ok(is_empty) => {
                if !is_empty && !force {
                    return Err(MigrateError::DatabaseNotEmpty {
                        name: config.typedb_database.clone(),
                    });
                }
                if !is_empty && force {
                    tracing::warn!("Database exists and is not empty, applying schema on top");
                }
            }
            Err(_) => {
                // Database exists but has no schema yet — safe to apply fresh
                tracing::info!("Database exists but has no schema, proceeding with fresh apply");
            }
        }
    }

    let schema_tql = std::fs::read_to_string(&config.schema_file).map_err(MigrateError::Io)?;
    let functions_tql =
        std::fs::read_to_string(&config.functions_file).map_err(MigrateError::Io)?;

    typedb_ops::apply_fresh_schema(&pool, &schema_tql, &functions_tql).await?;

    let tracker = Tracker::connect(&config.pg_url).await?;
    tracker.ensure_table().await?;

    println!("Full schema applied. Run `apply` to sync migration tracker.");

    Ok(())
}
