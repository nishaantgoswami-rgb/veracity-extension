//! Apply command handler.

use std::io::Write;
use std::path::Path;
use std::time::Instant;

use crate::config::MigrateConfig;
use crate::error::{MigrateError, Result};
use crate::migration::{discover_migrations, Safety};
use crate::tracker::Tracker;
use crate::typedb_ops;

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

    let mut pending: Vec<_> = discovered
        .iter()
        .filter(|m| !applied_versions.contains(&m.version))
        .cloned()
        .collect();

    // Verify checksums of already-applied migrations BEFORE any early returns
    // This ensures tampered migration files are detected even when up-to-date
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

    if pending.is_empty() {
        println!("Already up to date");
        return Ok(());
    }

    if let Some(v) = version {
        pending.retain(|m| m.version <= v);
    }

    let typedb_config = config.make_typedb_config(None);
    let pool = veracity_typedb::TypeDbPool::connect(&typedb_config)
        .await
        .map_err(|e| {
            MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
        })?;

    let mut applied_count = 0;

    for migration in &pending {
        if migration.safety == Safety::Unsafe {
            eprintln!(
                "WARNING: Migration {:04} ({}) is UNSAFE",
                migration.version, migration.description
            );
            tracing::warn!(
                "Migration {:04} is UNSAFE — operator must ensure backup exists before proceeding",
                migration.version
            );

            if let Some(reason) = &migration.reason {
                println!("Reason: {}", reason);
            }

            if let Some(data_mig) = &migration.data_migration {
                println!("Data-migration: {}", data_mig);
            }

            if !confirm {
                print!("Apply this migration? [y/N]: ");
                std::io::stdout().flush().ok();

                let mut input = String::new();
                let read_result = std::io::stdin().read_line(&mut input);
                if let Err(e) = read_result {
                    return Err(MigrateError::Io(std::io::Error::new(
                        std::io::ErrorKind::UnexpectedEof,
                        format!("Failed to read stdin: {}", e),
                    )));
                }

                if !input.trim().eq_ignore_ascii_case("y") {
                    // Per spec: "Anything else aborts" - halt entire apply run
                    eprintln!("Aborted.");
                    return Err(MigrateError::Aborted);
                }
            } else {
                tracing::info!("Skipping confirmation for unsafe migration in CI mode");
            }

            if migration.data_migration.is_none() {
                return Err(MigrateError::MissingDataMigration {
                    version: migration.version,
                });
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
                return Err(MigrateError::ValidationError(format!(
                    "Failed to apply migration {:04}: {}",
                    migration.version, e
                )));
            }
        }
    }

    if applied_count > 0 {
        let tracker_version = tracker.current_version().await?;
        println!(
            "\n{} migrations applied, current schema version: {}",
            applied_count, tracker_version
        );
    } else if dry_run {
        println!(
            "\nDry run complete — {} migration(s) shown, none applied",
            pending.len()
        );
    } else {
        println!("\nNo migrations applied");
    }

    Ok(())
}
