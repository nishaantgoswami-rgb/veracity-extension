//! Configuration for the migration tool.

use anyhow::{Context, Result};

/// Configuration for the migration tool.
/// Loaded from environment variables, with CLI flags taking precedence.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct MigrateConfig {
    /// PostgreSQL connection URL (DATABASE_URL env var)
    pub pg_url: String,

    /// TypeDB server address, e.g. "localhost:1729" (TYPEDB_HOST env var)
    pub typedb_host: String,

    /// TypeDB database name (TYPEDB_DATABASE env var, default: "veracity")
    pub typedb_database: String,

    /// TypeDB username (TYPEDB_USERNAME env var, default: "admin")
    pub typedb_username: String,

    /// TypeDB password (TYPEDB_PASSWORD env var, default: "password")
    pub typedb_password: String,

    /// Path to migrations directory (default: "schemas/typedb/migrations")
    pub migrations_dir: String,

    /// Path to canonical full schema file (default: "schemas/typedb/veracity-schema.tql")
    pub schema_file: String,

    /// Path to functions file (default: "schemas/typedb/veracity-functions.tql")
    pub functions_file: String,
}

impl MigrateConfig {
    /// Load configuration from environment variables.
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            pg_url: std::env::var("DATABASE_URL").context("DATABASE_URL is required")?,
            typedb_host: std::env::var("TYPEDB_HOST")
                .unwrap_or_else(|_| "localhost:1729".to_string()),
            typedb_database: std::env::var("TYPEDB_DATABASE")
                .unwrap_or_else(|_| "veracity".to_string()),
            typedb_username: std::env::var("TYPEDB_USERNAME")
                .unwrap_or_else(|_| "admin".to_string()),
            typedb_password: std::env::var("TYPEDB_PASSWORD")
                .unwrap_or_else(|_| "password".to_string()),
            migrations_dir: std::env::var("MIGRATIONS_DIR")
                .unwrap_or_else(|_| "schemas/typedb/migrations".to_string()),
            schema_file: std::env::var("SCHEMA_FILE")
                .unwrap_or_else(|_| "schemas/typedb/veracity-schema.tql".to_string()),
            functions_file: std::env::var("FUNCTIONS_FILE")
                .unwrap_or_else(|_| "schemas/typedb/veracity-functions.tql".to_string()),
        })
    }
}

impl MigrateConfig {
    /// Create a new config with CLI overrides applied.
    pub fn with_cli_overrides(
        pg_url: Option<String>,
        typedb_host: Option<String>,
        typedb_database: Option<String>,
        migrations_dir: Option<String>,
    ) -> Result<Self> {
        let mut config = Self::from_env()?;

        if let Some(url) = pg_url {
            config.pg_url = url;
        }
        if let Some(host) = typedb_host {
            config.typedb_host = host;
        }
        if let Some(db) = typedb_database {
            config.typedb_database = db;
        }
        if let Some(dir) = migrations_dir {
            config.migrations_dir = dir;
        }

        Ok(config)
    }

    /// Create a TypeDbConfig from this MigrateConfig.
    #[allow(dead_code)]
    pub fn make_typedb_config(&self, database: Option<&str>) -> veracity_typedb::TypeDbConfig {
        veracity_typedb::TypeDbConfig {
            host: self
                .typedb_host
                .split(':')
                .next()
                .unwrap_or("localhost")
                .to_string(),
            port: self
                .typedb_host
                .split(':')
                .nth(1)
                .and_then(|p| p.parse().ok())
                .unwrap_or(1729),
            database: database.unwrap_or(&self.typedb_database).to_string(),
            username: self.typedb_username.clone(),
            password: self.typedb_password.clone(),
            read_pool_size: 1,
            write_pool_size: 1,
            connect_timeout_secs: 10,
            query_timeout_secs: 30,
        }
    }
}
