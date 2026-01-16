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

    /// SearXNG instance URL for search
    pub searxng_url: String,

    /// Valid API keys for premium tier (comma-separated in env var)
    pub api_keys: Option<Vec<String>>,

    /// Rate limit: requests per hour for free tier
    pub rate_limit_free: u32,

    /// Rate limit: requests per hour for premium tier
    pub rate_limit_premium: u32,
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

        // SearXNG URL for search (default to localhost for development)
        let searxng_url =
            std::env::var("SEARXNG_URL").unwrap_or_else(|_| "http://localhost:8888".to_string());

        // Parse API keys from comma-separated string
        let api_keys = std::env::var("VCN_API_KEYS").ok().map(|s| {
            s.split(',')
                .map(|k| k.trim().to_string())
                .filter(|k| !k.is_empty())
                .collect()
        });

        let rate_limit_free = std::env::var("VCN_RATE_LIMIT_FREE")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(100);

        let rate_limit_premium = std::env::var("VCN_RATE_LIMIT_PREMIUM")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10000);

        Ok(Self {
            host,
            port,
            database_path,
            cn_data_url,
            searxng_url,
            api_keys,
            rate_limit_free,
            rate_limit_premium,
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
            searxng_url: "http://localhost:8888".to_string(),
            api_keys: None,
            rate_limit_free: 100,
            rate_limit_premium: 10000,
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
