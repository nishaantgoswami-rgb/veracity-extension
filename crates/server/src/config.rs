//! Server configuration.

use std::path::PathBuf;

use anyhow::{Context, Result};

/// Server configuration.
#[derive(Debug, Clone)]
pub struct Config {
    /// Host to bind to
    pub host: String,

    /// Port to listen on
    pub port: u16,

    /// Path to SQLite database
    pub database_path: PathBuf,

    /// URL to Community Notes TSV data (for sync)
    pub cn_data_url: Option<String>,

    /// API key for premium features (optional)
    pub api_key: Option<String>,
}

impl Config {
    /// Load configuration from environment variables.
    pub fn from_env() -> Result<Self> {
        let host = std::env::var("VCN_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());

        let port = std::env::var("VCN_PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse()
            .context("VCN_PORT must be a valid port number")?;

        let database_path = std::env::var("VCN_DATABASE_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("data/community_notes.db"));

        let cn_data_url = std::env::var("VCN_DATA_URL").ok();

        let api_key = std::env::var("VCN_API_KEY").ok();

        Ok(Self {
            host,
            port,
            database_path,
            cn_data_url,
            api_key,
        })
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 8080,
            database_path: PathBuf::from("data/community_notes.db"),
            cn_data_url: None,
            api_key: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = Config::default();
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 8080);
    }
}
