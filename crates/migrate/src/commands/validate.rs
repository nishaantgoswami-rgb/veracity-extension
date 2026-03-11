//! Validate command handler.

use std::path::Path;

use crate::config::MigrateConfig;
use crate::error::{MigrateError, Result};
use crate::migration::discover_migrations;
use crate::typedb_ops;

const INTERNAL_TYPES: &[&str] = &[
    // Veracity schema management types
    "schema-metadata",
    "schema-version",
    "schema-applied-at",
    // TypeDB 3.x built-in abstract root types
    "entity",
    "relation",
    "attribute",
    "thing",
];

/// Validate migration files without applying (for CI).
pub async fn run(config: &MigrateConfig, typedb_host_override: Option<&str>) -> Result<()> {
    // Use override host if provided, otherwise use config host
    let effective_host = typedb_host_override.unwrap_or(&config.typedb_host);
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

    // Note: discover_migrations() already checks for sequence gaps internally
    // so no need to duplicate that check here

    let typedb_config = if typedb_host_override.is_some() {
        // Create config with override host
        veracity_typedb::TypeDbConfig {
            host: effective_host
                .split(':')
                .next()
                .unwrap_or("localhost")
                .to_string(),
            port: effective_host
                .split(':')
                .nth(1)
                .and_then(|p| p.parse().ok())
                .unwrap_or(1729),
            database: db_name.clone(),
            username: config.typedb_username.clone(),
            password: config.typedb_password.clone(),
            read_pool_size: 1,
            write_pool_size: 1,
            connect_timeout_secs: 10,
            query_timeout_secs: 30,
        }
    } else {
        config.make_typedb_config(Some(&db_name))
    };
    let pool = match veracity_typedb::TypeDbPool::connect(&typedb_config).await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Error: TypeDB unreachable");
            eprintln!("{}", e);
            return Err(MigrateError::TypeDbUnreachable);
        }
    };

    for migration in &discovered {
        tracing::info!("Applying migration {:04} for validation", migration.version);

        if let Err(e) = typedb_ops::apply_schema_tql(&pool, &migration.content).await {
            eprintln!("ERROR: Migration {:04} failed to apply", migration.version);
            eprintln!("{}", e);

            let _ = delete_database(&typedb_config).await;
            return Err(MigrateError::ValidationError(format!(
                "Migration {:04} failed: {}",
                migration.version, e
            )));
        }
    }

    let defined_types = get_defined_types(&pool).await?;

    let schema_content = std::fs::read_to_string(&config.schema_file).map_err(MigrateError::Io)?;
    let canonical_types = extract_type_names(&schema_content);

    let internal_types: std::collections::HashSet<String> =
        INTERNAL_TYPES.iter().map(|s| s.to_string()).collect();

    let defined_filtered: std::collections::HashSet<String> =
        defined_types.difference(&internal_types).cloned().collect();

    let missing: Vec<String> = canonical_types
        .difference(&defined_filtered)
        .cloned()
        .collect();
    let extra: Vec<String> = defined_filtered
        .difference(&canonical_types)
        .cloned()
        .collect();

    let _ = delete_database(&typedb_config).await;

    if missing.is_empty() && extra.is_empty() {
        println!("PASSED");
        Ok(())
    } else {
        eprintln!("FAILED: Schema mismatch");
        if !missing.is_empty() {
            eprintln!("Missing types: {:?}", missing);
        }
        if !extra.is_empty() {
            eprintln!("Extra types: {:?}", extra);
        }
        Err(MigrateError::ValidationMismatch { missing, extra })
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

    let typeql = "match $t type $type_label; select $type_label;";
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
                if let Some(label) = concept.try_get_label() {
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
