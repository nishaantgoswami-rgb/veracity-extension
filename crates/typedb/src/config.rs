//! TypeDB connection configuration.

use std::env;

use tracing::warn;

/// Configuration for connecting to a TypeDB database.
#[derive(Debug, Clone)]
pub struct TypeDbConfig {
    /// TypeDB host (default: "localhost")
    pub host: String,
    /// TypeDB port (default: 1729)
    pub port: u16,
    /// Database name (default: "veracity")
    pub database: String,
    /// Username for authentication (default: "admin")
    pub username: String,
    /// Password for authentication (default: "password")
    pub password: String,
    /// Max connections in the read pool (default: 12)
    pub read_pool_size: usize,
    /// Max connections in the write pool (default: 4)
    pub write_pool_size: usize,
    /// Connection timeout in seconds (default: 10)
    pub connect_timeout_secs: u64,
    /// Query timeout in seconds (default: 30)
    pub query_timeout_secs: u64,
}

impl TypeDbConfig {
    /// Load configuration from environment variables.
    pub fn from_env() -> Self {
        let password = env::var("TYPEDB_PASSWORD").unwrap_or_else(|_| {
            warn!("Using default TypeDB password");
            "password".to_string()
        });

        Self {
            host: env::var("TYPEDB_HOST").unwrap_or_else(|_| "localhost".to_string()),
            port: env::var("TYPEDB_PORT")
                .unwrap_or_else(|_| "1729".to_string())
                .parse()
                .unwrap_or(1729),
            database: env::var("TYPEDB_DATABASE").unwrap_or_else(|_| "veracity".to_string()),
            username: env::var("TYPEDB_USERNAME").unwrap_or_else(|_| "admin".to_string()),
            password,
            read_pool_size: env::var("TYPEDB_READ_POOL_SIZE")
                .unwrap_or_else(|_| "12".to_string())
                .parse()
                .unwrap_or(12),
            write_pool_size: env::var("TYPEDB_WRITE_POOL_SIZE")
                .unwrap_or_else(|_| "4".to_string())
                .parse()
                .unwrap_or(4),
            connect_timeout_secs: env::var("TYPEDB_CONNECT_TIMEOUT_SECS")
                .unwrap_or_else(|_| "10".to_string())
                .parse()
                .unwrap_or(10),
            query_timeout_secs: env::var("TYPEDB_QUERY_TIMEOUT_SECS")
                .unwrap_or_else(|_| "30".to_string())
                .parse()
                .unwrap_or(30),
        }
    }

    /// Get the address string (host:port).
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

impl Default for TypeDbConfig {
    fn default() -> Self {
        Self::from_env()
    }
}
