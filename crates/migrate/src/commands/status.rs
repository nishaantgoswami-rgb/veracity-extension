//! Status command handler.

use crate::config::MigrateConfig;
use crate::error::Result;
use crate::migration::discover_migrations;
use crate::tracker::Tracker;
use crate::typedb_ops;

/// Show applied and pending migrations.
pub async fn run(config: &MigrateConfig) -> Result<()> {
    tracing::info!("Fetching migration status");

    let migrations_path = std::path::Path::new(&config.migrations_dir);
    let discovered = discover_migrations(migrations_path)?;

    let tracker = Tracker::connect(&config.pg_url).await?;
    tracker.ensure_table().await?;
    let applied = tracker.applied().await?;

    let applied_versions: std::collections::HashSet<u32> =
        applied.iter().map(|m| m.version).collect();

    let pending: Vec<_> = discovered
        .iter()
        .filter(|m| !applied_versions.contains(&m.version))
        .collect();

    let typedb_config = config.make_typedb_config(None);
    let pool = veracity_typedb::TypeDbPool::connect(&typedb_config)
        .await
        .map_err(|e| {
            crate::error::MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(
                e.to_string(),
            ))
        })?;

    let typedb_version = typedb_ops::read_schema_version(&pool).await?;
    let pg_version = tracker.current_version().await?;

    println!("TypeDB Schema Migration Status");
    println!(
        "Database: {} @ {}",
        config.typedb_database, config.typedb_host
    );
    println!("Tracker:  PostgreSQL @ {}", config.pg_url);
    println!();

    println!("Applied migrations:");
    if applied.is_empty() {
        println!("  (none)");
    } else {
        for m in &applied {
            let applied_at = m.applied_at.format("%Y-%m-%d %H:%M");
            println!(
                "  {:04}  {:<45} {}  OK",
                m.version, m.description, applied_at
            );
        }
    }
    println!();

    println!("Pending migrations:");
    if pending.is_empty() {
        println!("  (none)");
    } else {
        for m in &pending {
            let safety = if m.safety == crate::migration::Safety::Unsafe {
                "UNSAFE — backup required"
            } else {
                "SAFE"
            };
            println!("  {:04}  {:<45} [{}]", m.version, m.description, safety);
        }
    }
    println!();

    let typedb_v_str = typedb_version
        .map(|v| v.to_string())
        .unwrap_or_else(|| "(schema-metadata not yet defined)".to_string());
    println!("TypeDB schema version:     {}", typedb_v_str);
    println!("PostgreSQL tracker version: {}", pg_version);

    let status = match (typedb_version, pg_version) {
        (Some(tv), pv) if tv == pv => "CONSISTENT",
        (None, 0) => "CONSISTENT",
        _ => "INCONSISTENT — run `veracity-migrate repair`",
    };
    println!("Status: {}", status);

    Ok(())
}
