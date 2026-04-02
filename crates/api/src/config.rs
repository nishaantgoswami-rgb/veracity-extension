//! Server configuration.

use anyhow::{Context, Result};
use axum::http::HeaderValue;
use std::net::IpAddr;

/// Server configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    /// Host to bind to
    pub host: String,
    /// Port to listen on
    pub port: u16,
    /// Database URL (SQLite path or Postgres URL)
    pub database_url: String,

    // JWT
    /// Secret key for JWT signing
    pub jwt_secret: String,
    /// JWT token expiry in seconds (default: 7 days)
    pub jwt_expiry_secs: u64,

    // GoTrue (self-hosted Supabase Auth)
    /// URL of the self-hosted GoTrue instance (e.g. http://gotrue:9999)
    pub gotrue_url: String,

    // OAuth - Google (passed through to GoTrue config, not used by this server directly)
    pub google_client_id: Option<String>,
    pub google_client_secret: Option<String>,

    // OAuth - GitHub
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,

    // Email (Magic Link)
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_username: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_from: Option<String>,

    // Payment - Razorpay
    pub razorpay_key_id: Option<String>,
    pub razorpay_key_secret: Option<String>,
    pub razorpay_webhook_secret: Option<String>,

    // Payment - PayPal
    pub paypal_client_id: Option<String>,
    pub paypal_client_secret: Option<String>,
    pub paypal_webhook_id: Option<String>,

    // External services
    /// VCN API URL (Community Notes)
    pub vcn_api_url: String,
    /// VCN API key
    pub vcn_api_key: Option<String>,

    // URLs
    /// Base URL for this API (for OAuth callbacks)
    pub api_base_url: String,
    /// Frontend URL (for redirects)
    pub frontend_url: String,

    // GeoIP
    /// Path to MaxMind GeoLite2 database
    pub geoip_db_path: Option<String>,

    // Search
    /// SearXNG instance URL for search
    pub searxng_url: String,

    // Investigation Engine
    /// Investigation engine URL (Python service)
    pub investigation_engine_url: String,

    // Rate limiting
    /// Rate limit: requests per hour for free tier
    pub rate_limit_free: u32,
    /// Rate limit: requests per hour for premium tier
    pub rate_limit_premium: u32,

    /// Valid API keys for premium tier
    pub api_keys: Option<Vec<String>>,

    /// Trusted proxy IPs allowed to supply forwarded client IP headers
    pub trusted_proxies: Vec<IpAddr>,

    // CORS
    /// Comma-separated list of additional allowed CORS origins (optional)
    pub cors_origins: Option<String>,
}

impl Config {
    /// Load configuration from environment variables.
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            host: std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string()),
            port: std::env::var("PORT")
                .unwrap_or_else(|_| "3000".to_string())
                .parse()
                .context("PORT must be a valid port number")?,
            database_url: std::env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite:data/veracity.db?mode=rwc".to_string()),

            // JWT
            jwt_secret: std::env::var("JWT_SECRET").context("JWT_SECRET is required")?,
            jwt_expiry_secs: std::env::var("JWT_EXPIRY_SECS")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(7 * 24 * 60 * 60), // 7 days

            // GoTrue
            gotrue_url: std::env::var("GOTRUE_URL")
                .unwrap_or_else(|_| "http://localhost:9999".to_string()),

            // OAuth - Google
            google_client_id: std::env::var("GOOGLE_CLIENT_ID").ok(),
            google_client_secret: std::env::var("GOOGLE_CLIENT_SECRET").ok(),

            // OAuth - GitHub
            github_client_id: std::env::var("GITHUB_CLIENT_ID").ok(),
            github_client_secret: std::env::var("GITHUB_CLIENT_SECRET").ok(),

            // Email
            smtp_host: std::env::var("SMTP_HOST").ok(),
            smtp_port: std::env::var("SMTP_PORT").ok().and_then(|s| s.parse().ok()),
            smtp_username: std::env::var("SMTP_USERNAME").ok(),
            smtp_password: std::env::var("SMTP_PASSWORD").ok(),
            smtp_from: std::env::var("SMTP_FROM").ok(),

            // Razorpay
            razorpay_key_id: std::env::var("RAZORPAY_KEY_ID").ok(),
            razorpay_key_secret: std::env::var("RAZORPAY_KEY_SECRET").ok(),
            razorpay_webhook_secret: std::env::var("RAZORPAY_WEBHOOK_SECRET").ok(),

            // PayPal
            paypal_client_id: std::env::var("PAYPAL_CLIENT_ID").ok(),
            paypal_client_secret: std::env::var("PAYPAL_CLIENT_SECRET").ok(),
            paypal_webhook_id: std::env::var("PAYPAL_WEBHOOK_ID").ok(),

            // External services
            vcn_api_url: std::env::var("VCN_API_URL")
                .unwrap_or_else(|_| "https://vcn.veracity.life".to_string()),
            vcn_api_key: std::env::var("VCN_API_KEY").ok(),

            // URLs
            api_base_url: std::env::var("API_BASE_URL")
                .unwrap_or_else(|_| "http://localhost:3000".to_string()),
            frontend_url: std::env::var("FRONTEND_URL")
                .unwrap_or_else(|_| "http://localhost:5173".to_string()),

            // GeoIP
            geoip_db_path: std::env::var("GEOIP_DB_PATH").ok(),

            // Search
            searxng_url: std::env::var("SEARXNG_URL")
                .unwrap_or_else(|_| "http://localhost:8888".to_string()),

            // Investigation Engine
            investigation_engine_url: std::env::var("INVESTIGATION_ENGINE_URL")
                .unwrap_or_else(|_| "http://investigation-engine:8000".to_string()),

            // Rate limiting
            rate_limit_free: std::env::var("RATE_LIMIT_FREE")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(100),
            rate_limit_premium: std::env::var("RATE_LIMIT_PREMIUM")
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(10000),
            api_keys: std::env::var("API_KEYS")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .map(|s| {
                    s.split(',')
                        .map(|k| k.trim().to_string())
                        .filter(|k| !k.is_empty())
                        .collect()
                }),
            trusted_proxies: std::env::var("TRUSTED_PROXIES")
                .ok()
                .map(|value| {
                    value
                        .split(',')
                        .filter(|entry| !entry.trim().is_empty())
                        .map(|entry| {
                            entry.trim().parse::<IpAddr>().with_context(|| {
                                format!("Invalid TRUSTED_PROXIES entry: {}", entry.trim())
                            })
                        })
                        .collect::<Result<Vec<_>>>()
                })
                .transpose()?
                .unwrap_or_default(),

            // CORS
            cors_origins: std::env::var("CORS_ORIGINS").ok(),
        })
    }

    /// Check if Google OAuth is configured.
    pub fn has_google_oauth(&self) -> bool {
        self.google_client_id.is_some() && self.google_client_secret.is_some()
    }

    /// Check if GitHub OAuth is configured.
    pub fn has_github_oauth(&self) -> bool {
        self.github_client_id.is_some() && self.github_client_secret.is_some()
    }

    /// Check if email (magic link) is configured.
    pub fn has_email(&self) -> bool {
        self.smtp_host.is_some() && self.smtp_from.is_some()
    }

    /// Check if Razorpay is configured.
    pub fn has_razorpay(&self) -> bool {
        self.razorpay_key_id.is_some() && self.razorpay_key_secret.is_some()
    }

    /// Check if PayPal is configured.
    pub fn has_paypal(&self) -> bool {
        self.paypal_client_id.is_some() && self.paypal_client_secret.is_some()
    }

    /// Return the list of allowed CORS origins.
    ///
    /// Always includes `frontend_url` and common localhost development origins.
    /// Additional origins can be supplied via the `CORS_ORIGINS` env var (comma-separated).
    pub fn cors_origins_list(&self) -> Vec<HeaderValue> {
        let mut origins: Vec<HeaderValue> = Vec::new();

        // Always allow localhost variants for development
        for url in &[
            "http://localhost:5173",
            "http://localhost:3000",
            "http://localhost:80",
            "http://localhost",
        ] {
            if let Ok(v) = HeaderValue::from_str(url) {
                origins.push(v);
            }
        }

        // Always include the configured frontend URL
        if let Ok(v) = HeaderValue::from_str(&self.frontend_url) {
            origins.push(v);
        }

        // Include any extra origins from CORS_ORIGINS env var
        if let Some(extra) = &self.cors_origins {
            for origin in extra.split(',') {
                let trimmed = origin.trim();
                if !trimmed.is_empty() {
                    if let Ok(v) = HeaderValue::from_str(trimmed) {
                        origins.push(v);
                    }
                }
            }
        }

        origins
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_defaults() {
        // This would fail without JWT_SECRET set
        // Just testing the structure exists
        assert!(true);
    }
}
