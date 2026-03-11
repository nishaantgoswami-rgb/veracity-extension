//! Apply command handler.

use std::path::Path;
use std::time::Instant;

use crate::config::MigrateConfig;
use crate::error::{MigrateError, Result};
use crate::migration::{discover_migrations, Safety};
use crate::tracker::Tracker;
use crate::typedb_ops;

const TYPEDB_USERNAME: &str = "admin";
const TYPEDB_PASSWORD: &str = "password";

/// Apply pending migrations to the database.
pub async fn run(
    config: &MigrateConfig,
    version: Option<u32>,
    dry_run: bool,
    confirm: bool,
) -> Result<()> {
    tracing::info!("Starting migration apply");

    let migrations_path = Path::new(&config.migrations_dir);
    let discovered = discover_migrations(migrations_path)?;

    let tracker = Tracker::connect(&config.pg_url).await?;
    tracker.ensure_table().await?;

    let applied = tracker.applied().await?;
    let applied_versions: std::collections::HashSet<u32> =
        applied.iter().map(|m| m.version).collect();

    let pending: Vec<_> = discovered
        .iter()
        .filter(|m| !applied_versions.contains(&m.version))
        .cloned()
        .collect();

    if pending.is_empty() {
        println!("Already up to date");
        return Ok(());
    }

    let pending = if let Some(v) = version {
        pending.into_iter().filter(|m| m.version <= v).collect()
    } else {
        pending
    };

    for applied_migration in &applied {
        if let Some(disk_migration) = discovered
            .iter()
            .find(|m| m.version == applied_migration.version)
        {
            if disk_migration.checksum != applied_migration.checksum {
                return Err(MigrateError::ChecksumMismatch {
                    version: applied_migration.version,
                    description: applied_migration.description.clone(),
                });
            }
        }
    }

    let mut applied_count = 0;

    for migration in &pending {
        if migration.safety == Safety::Unsafe {
            eprintln!(
                "WARNING: Migration {:04} ({}) is UNSAFE",
                migration.version, migration.description
            );
            if let Some(data_mig) = &migration.data_migration {
                println!("Data-migration: {}", data_mig);
            } else {
                return Err(MigrateError::MissingDataMigration {
                    version: migration.version,
                });
            }

            if !confirm {
                print!("Apply this migration? [y/N]: ");
                std::io::Write::flush(&mut std::io::stdout()).ok();

                let mut input = String::new();
                if std::io::stdin().read_line(&mut input).is_err() {
                    return Ok(());
                }

                if !input.trim().eq_ignore_ascii_case("y") {
                    println!("Aborted.");
                    return Ok(());
                }
            } else {
                tracing::warn!("Skipping confirmation for unsafe migration in CI mode");
            }
        }

        if dry_run {
            println!(
                "\n=== Migration {:04}: {} ===",
                migration.version, migration.description
            );
            println!("{}", migration.content);
            continue;
        }

        let start = Instant::now();

        let typedb_config = veracity_typedb::TypeDbConfig {
            host: config
                .typedb_host
                .split(':')
                .next()
                .unwrap_or("localhost")
                .to_string(),
            port: config
                .typedb_host
                .split(':')
                .nth(1)
                .and_then(|p| p.parse().ok())
                .unwrap_or(1729),
            database: config.typedb_database.clone(),
            username: TYPEDB_USERNAME.to_string(),
            password: TYPEDB_PASSWORD.to_string(),
            read_pool_size: 1,
            write_pool_size: 1,
            connect_timeout_secs: 10,
            query_timeout_secs: 30,
        };

        let pool = veracity_typedb::TypeDbPool::connect(&typedb_config)
            .await
            .map_err(|e| {
                MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
            })?;

        let apply_result = typedb_ops::apply_schema_tql(&pool, &migration.content).await;

        match apply_result {
            Ok(()) => {
                let duration = start.elapsed().as_millis() as u64;

                if typedb_ops::schema_metadata_exists(&pool).await? {
                    typedb_ops::update_schema_metadata(&pool, migration.version).await?;
                } else {
                    match typedb_ops::create_schema_metadata(&pool, migration.version).await {
                        Ok(()) => {}
                        Err(e) => {
                            tracing::debug!(
                                "Could not create schema-metadata (type may be defined later): {}",
                                e
                            );
                        }
                    }
                }

                tracker.record_applied(migration, duration).await?;

                applied_count += 1;
                println!(
                    "Applied {:04}: {} OK",
                    migration.version, migration.description
                );
            }
            Err(e) => {
                eprintln!(
                    "ERROR: Failed to apply migration {:04} ({})",
                    migration.version, migration.description
                );
                eprintln!("{}", e);
                std::process::exit(1);
            }
        }
    }

    if applied_count > 0 || !pending.is_empty() {
        let tracker_version = tracker.current_version().await?;
        println!(
            "\n{} migrations applied, current schema version: {}",
            applied_count, tracker_version
        );
    } else {
        println!("Already up to date");
    }

    Ok(())
}
