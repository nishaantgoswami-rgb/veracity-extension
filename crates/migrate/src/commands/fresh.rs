//! Fresh command handler.

use crate::config::MigrateConfig;
use crate::error::{MigrateError, Result};
use crate::tracker::Tracker;
use crate::typedb_ops;

/// Apply the full canonical schema to an empty database.
pub async fn run(config: &MigrateConfig, force: bool) -> Result<()> {
    tracing::info!("Starting fresh schema apply");

    let typedb_config = config.make_typedb_config(None);

    let pool = veracity_typedb::TypeDbPool::connect(&typedb_config)
        .await
        .map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
        })?;

    let is_empty = typedb_ops::is_database_empty(&pool).await?;

    if !is_empty && !force {
        return Err(MigrateError::DatabaseNotEmpty {
            name: config.typedb_database.clone(),
        });
    }

    if !is_empty && force {
        tracing::warn!("Database exists and is not empty, applying schema on top");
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
