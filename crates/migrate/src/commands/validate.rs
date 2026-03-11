//! Validate command handler.

use std::path::Path;

use crate::config::MigrateConfig;
use crate::error::{MigrateError, Result};
use crate::migration::discover_migrations;
use crate::typedb_ops;

const TYPEDB_USERNAME: &str = "admin";
const TYPEDB_PASSWORD: &str = "password";

/// Validate migration files without applying (for CI).
pub async fn run(config: &MigrateConfig, typedb_host_override: Option<String>) -> Result<()> {
    let host = typedb_host_override.unwrap_or_else(|| config.typedb_host.clone());
    let db_name = format!(
        "veracity-validate-{}",
        chrono::Utc::now().format("%Y%m%d%H%M%S")
    );

    tracing::info!("Starting validation with temp database: {}", db_name);

    let migrations_path = Path::new(&config.migrations_dir);
    let discovered = discover_migrations(migrations_path)?;

    if discovered.is_empty() {
        println!("No migration files found");
        return Ok(());
    }

    let mut last_version = 0u32;
    for migration in &discovered {
        if migration.version != last_version + 1 {
            return Err(MigrateError::SequenceGap {
                expected: last_version + 1,
                found: migration.version,
            });
        }
        last_version = migration.version;
    }

    let typedb_config = veracity_typedb::TypeDbConfig {
        host: host.split(':').next().unwrap_or("localhost").to_string(),
        port: host
            .split(':')
            .nth(1)
            .and_then(|p| p.parse().ok())
            .unwrap_or(1729),
        database: db_name.clone(),
        username: TYPEDB_USERNAME.to_string(),
        password: TYPEDB_PASSWORD.to_string(),
        read_pool_size: 1,
        write_pool_size: 1,
        connect_timeout_secs: 10,
        query_timeout_secs: 30,
    };

    let pool = match veracity_typedb::TypeDbPool::connect(&typedb_config).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Error: TypeDB unreachable");
            eprintln!("{}", e);
            std::process::exit(2);
        }
    };

    for migration in &discovered {
        tracing::info!("Applying migration {:04} for validation", migration.version);

        if let Err(e) = typedb_ops::apply_schema_tql(&pool, &migration.content).await {
            eprintln!("ERROR: Migration {:04} failed to apply", migration.version);
            eprintln!("{}", e);

            let _ = delete_database(&typedb_config).await;
            std::process::exit(1);
        }
    }

    let defined_types = get_defined_types(&pool).await?;

    let schema_content =
        std::fs::read_to_string(&config.schema_file).map_err(MigrateError::Io)?;
    let canonical_types = extract_type_names(&schema_content);

    let missing: Vec<_> = canonical_types
        .iter()
        .filter(|t| !defined_types.contains(*t))
        .cloned()
        .collect();
    let extra: Vec<_> = defined_types
        .iter()
        .filter(|t| !canonical_types.contains(*t))
        .cloned()
        .collect();

    let _ = delete_database(&typedb_config).await;

    if missing.is_empty() && extra.is_empty() {
        println!("PASSED");
        std::process::exit(0);
    } else {
        eprintln!("FAILED: Schema mismatch");
        if !missing.is_empty() {
            eprintln!("Missing types: {:?}", missing);
        }
        if !extra.is_empty() {
            eprintln!("Extra types: {:?}", extra);
        }
        std::process::exit(1);
    }
}

async fn delete_database(config: &veracity_typedb::TypeDbConfig) -> Result<()> {
    use typedb_driver::{Credentials, DriverOptions, TypeDBDriver};

    let address = format!("{}:{}", config.host, config.port);
    let credentials = Credentials::new(&config.username, &config.password);
    let driver_options = DriverOptions::new(false, None).map_err(|e| {
        crate::error::MigrateError::TypeDb(veracity_typedb::TypeDbError::Connection(e.to_string()))
    })?;

    let driver = match TypeDBDriver::new(&address, credentials, driver_options).await {
        Ok(d) => d,
        Err(_) => return Ok(()),
    };

    if driver
        .databases()
        .contains(&config.database)
        .await
        .unwrap_or(false)
    {
        let db = driver.databases().get(&config.database).await.ok();
        if let Some(database) = db {
            let _ = database.delete().await;
        }
    }

    Ok(())
}

async fn get_defined_types(
    pool: &veracity_typedb::TypeDbPool,
) -> Result<std::collections::HashSet<String>> {
    let tx = pool.read_transaction().await.map_err(|e| {
        crate::error::MigrateError::TypeDb(veracity_typedb::TypeDbError::Transaction(e.to_string()))
    })?;

    let typeql = "match $t type $type_label;";
    let answer = tx.query_raw(typeql).await.map_err(|e| {
        crate::error::MigrateError::TypeDb(veracity_typedb::TypeDbError::Query(e.to_string()))
    })?;

    use futures::StreamExt;
    use typedb_driver::answer::QueryAnswer;

    let mut types = std::collections::HashSet::new();

    if let QueryAnswer::ConceptRowStream(_header, mut stream) = answer {
        while let Some(row_result) = stream.next().await {
            let row = row_result.map_err(|e| {
                crate::error::MigrateError::TypeDb(veracity_typedb::TypeDbError::Query(
                    e.to_string(),
                ))
            })?;
            if let Some(concept) = row.get("type_label").ok().flatten() {
                if let Some(label) = concept.try_get_string() {
                    types.insert(label.to_string());
                }
            }
        }
    }

    tx.rollback().await.ok();
    Ok(types)
}

fn extract_type_names(schema_content: &str) -> std::collections::HashSet<String> {
    let mut types = std::collections::HashSet::new();

    for line in schema_content.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("entity ") || trimmed.starts_with("entity,") {
            if let Some(name) = trimmed
                .strip_prefix("entity ")
                .or_else(|| trimmed.strip_prefix("entity,"))
                .and_then(|s| s.split(',').next())
                .and_then(|s| s.split_whitespace().next())
            {
                if !name.starts_with('@') && !name.is_empty() {
                    types.insert(name.to_string());
                }
            }
        }

        if trimmed.starts_with("relation ") || trimmed.starts_with("relation,") {
            if let Some(name) = trimmed
                .strip_prefix("relation ")
                .or_else(|| trimmed.strip_prefix("relation,"))
                .and_then(|s| s.split(',').next())
                .and_then(|s| s.split_whitespace().next())
            {
                if !name.starts_with('@') && !name.is_empty() {
                    types.insert(name.to_string());
                }
            }
        }

        if trimmed.starts_with("attribute ") || trimmed.starts_with("attribute,") {
            if let Some(name) = trimmed
                .strip_prefix("attribute ")
                .or_else(|| trimmed.strip_prefix("attribute,"))
                .and_then(|s| s.split(',').next())
                .and_then(|s| s.split_whitespace().next())
            {
                if !name.starts_with('@') && !name.is_empty() {
                    types.insert(name.to_string());
                }
            }
        }
    }

    types
}
