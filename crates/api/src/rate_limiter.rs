//! Rate limiting middleware for public API routes.

use std::{
    collections::HashMap,
    net::IpAddr,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use tokio::sync::RwLock;

use crate::config::Config;

#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    pub free_requests_per_window: u32,
    pub premium_requests_per_window: u32,
    pub window_duration: Duration,
}

impl From<&Config> for RateLimitConfig {
    fn from(config: &Config) -> Self {
        Self {
            free_requests_per_window: config.rate_limit_free,
            premium_requests_per_window: config.rate_limit_premium,
            window_duration: Duration::from_secs(3600),
        }
    }
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            free_requests_per_window: 100,
            premium_requests_per_window: 10000,
            window_duration: Duration::from_secs(3600),
        }
    }
}

#[derive(Debug)]
struct RateLimitEntry {
    count: u32,
    window_start: Instant,
}

#[derive(Debug, Default)]
pub struct RateLimiter {
    ip_limits: RwLock<HashMap<IpAddr, RateLimitEntry>>,
    key_limits: RwLock<HashMap<String, RateLimitEntry>>,
    config: RateLimitConfig,
}

impl RateLimiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            ip_limits: RwLock::new(HashMap::new()),
            key_limits: RwLock::new(HashMap::new()),
            config,
        }
    }

    pub async fn check_ip(&self, ip: IpAddr) -> (bool, u32, u64) {
        let mut limits = self.ip_limits.write().await;
        let now = Instant::now();
        let max = self.config.free_requests_per_window;

        let entry = limits.entry(ip).or_insert(RateLimitEntry {
            count: 0,
            window_start: now,
        });

        if now.duration_since(entry.window_start) >= self.config.window_duration {
            entry.count = 0;
            entry.window_start = now;
        }

        let reset_in = self
            .config
            .window_duration
            .saturating_sub(now.duration_since(entry.window_start))
            .as_secs();

        if entry.count >= max {
            (false, 0, reset_in)
        } else {
            entry.count += 1;
            (true, max - entry.count, reset_in)
        }
    }

    pub async fn check_key(&self, key: &str) -> (bool, u32, u64) {
        let mut limits = self.key_limits.write().await;
        let now = Instant::now();
        let max = self.config.premium_requests_per_window;

        let entry = limits.entry(key.to_string()).or_insert(RateLimitEntry {
            count: 0,
            window_start: now,
        });

        if now.duration_since(entry.window_start) >= self.config.window_duration {
            entry.count = 0;
            entry.window_start = now;
        }

        let reset_in = self
            .config
            .window_duration
            .saturating_sub(now.duration_since(entry.window_start))
            .as_secs();

        if entry.count >= max {
            (false, 0, reset_in)
        } else {
            entry.count += 1;
            (true, max - entry.count, reset_in)
        }
    }
}

#[derive(Serialize)]
struct AuthErrorResponse {
    error: String,
    code: String,
}

fn extract_forwarded_client_ip(req: &Request) -> Option<IpAddr> {
    if let Some(forwarded) = req.headers().get("x-forwarded-for") {
        if let Ok(value) = forwarded.to_str() {
            if let Some(first_ip) = value.split(',').next() {
                if let Ok(ip) = first_ip.trim().parse() {
                    return Some(ip);
                }
            }
        }
    }

    if let Some(real_ip) = req.headers().get("x-real-ip") {
        if let Ok(value) = real_ip.to_str() {
            if let Ok(ip) = value.trim().parse() {
                return Some(ip);
            }
        }
    }

    None
}

fn extract_socket_ip(req: &Request) -> Option<IpAddr> {
    req.extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|connect_info| connect_info.0.ip())
}

fn extract_client_ip(req: &Request, trusted_proxies: &[IpAddr]) -> Option<IpAddr> {
    match extract_socket_ip(req) {
        Some(peer_ip) if trusted_proxies.contains(&peer_ip) => {
            extract_forwarded_client_ip(req).or(Some(peer_ip))
        }
        Some(peer_ip) => Some(peer_ip),
        None => extract_forwarded_client_ip(req),
    }
}

fn extract_api_key(req: &Request) -> Option<String> {
    // Only check x-api-key header for API keys.
    // Authorization: Bearer tokens are JWTs handled by the auth middleware,
    // not API keys for rate limiting.
    if let Some(key) = req.headers().get("x-api-key") {
        if let Ok(value) = key.to_str() {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }

    None
}

pub async fn rate_limit_middleware(
    State(state): State<Arc<RateLimiterState>>,
    req: Request,
    next: Next,
) -> Response {
    let api_key = extract_api_key(&req);
    let client_ip =
        extract_client_ip(&req, &state.trusted_proxies).unwrap_or(IpAddr::from([127, 0, 0, 1]));

    let limiter = &state.limiter;
    let valid_keys = &state.valid_api_keys;

    let (allowed, remaining, reset) = if let Some(ref key) = api_key {
        if let Some(keys) = valid_keys {
            if keys.iter().any(|k| k == key) {
                limiter.check_key(key).await
            } else {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(AuthErrorResponse {
                        error: "Invalid API key".to_string(),
                        code: "INVALID_API_KEY".to_string(),
                    }),
                )
                    .into_response();
            }
        } else {
            limiter.check_ip(client_ip).await
        }
    } else {
        limiter.check_ip(client_ip).await
    };

    if !allowed {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            [
                ("X-RateLimit-Remaining", remaining.to_string()),
                ("X-RateLimit-Reset", reset.to_string()),
                ("Retry-After", reset.to_string()),
            ],
            Json(AuthErrorResponse {
                error: "Rate limit exceeded".to_string(),
                code: "RATE_LIMIT_EXCEEDED".to_string(),
            }),
        )
            .into_response();
    }

    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(
        "X-RateLimit-Remaining",
        remaining.to_string().parse().unwrap(),
    );
    headers.insert("X-RateLimit-Reset", reset.to_string().parse().unwrap());

    response
}

pub struct RateLimiterState {
    pub limiter: Arc<RateLimiter>,
    pub valid_api_keys: Option<Vec<String>>,
    pub trusted_proxies: Vec<IpAddr>,
}

impl RateLimiterState {
    pub fn new(config: &Config) -> Self {
        Self {
            limiter: Arc::new(RateLimiter::new(RateLimitConfig::from(config))),
            valid_api_keys: config.api_keys.clone(),
            trusted_proxies: config.trusted_proxies.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_rate_limiter_ip() {
        let limiter = RateLimiter::new(RateLimitConfig {
            free_requests_per_window: 3,
            premium_requests_per_window: 10,
            window_duration: Duration::from_secs(60),
        });

        let ip: IpAddr = "192.168.1.1".parse().unwrap();

        let (allowed, remaining, _) = limiter.check_ip(ip).await;
        assert!(allowed);
        assert_eq!(remaining, 2);

        let (allowed, remaining, _) = limiter.check_ip(ip).await;
        assert!(allowed);
        assert_eq!(remaining, 1);

        let (allowed, remaining, _) = limiter.check_ip(ip).await;
        assert!(allowed);
        assert_eq!(remaining, 0);

        let (allowed, remaining, _) = limiter.check_ip(ip).await;
        assert!(!allowed);
        assert_eq!(remaining, 0);
    }

    #[tokio::test]
    async fn test_rate_limiter_key() {
        let limiter = RateLimiter::new(RateLimitConfig {
            free_requests_per_window: 3,
            premium_requests_per_window: 5,
            window_duration: Duration::from_secs(60),
        });

        let key = "test-api-key";

        for i in (0..5).rev() {
            let (allowed, remaining, _) = limiter.check_key(key).await;
            assert!(allowed);
            assert_eq!(remaining, i as u32);
        }

        let (allowed, _, _) = limiter.check_key(key).await;
        assert!(!allowed);
    }

    #[tokio::test]
    async fn test_different_ips_have_separate_limits() {
        let limiter = RateLimiter::new(RateLimitConfig {
            free_requests_per_window: 2,
            premium_requests_per_window: 10,
            window_duration: Duration::from_secs(60),
        });

        let ip1: IpAddr = "192.168.1.1".parse().unwrap();
        let ip2: IpAddr = "192.168.1.2".parse().unwrap();

        let (allowed, _, _) = limiter.check_ip(ip1).await;
        assert!(allowed);

        let (allowed, _, _) = limiter.check_ip(ip1).await;
        assert!(allowed);

        let (allowed, _, _) = limiter.check_ip(ip1).await;
        assert!(!allowed);

        let (allowed, _, _) = limiter.check_ip(ip2).await;
        assert!(allowed);
    }

    #[test]
    fn test_rate_limit_config_from_config() {
        let config = Config {
            host: "0.0.0.0".to_string(),
            port: 3000,
            database_url: "sqlite:data/test.db".to_string(),
            jwt_secret: "test-secret".to_string(),
            jwt_expiry_secs: 86400,
            gotrue_url: "http://localhost:9999".to_string(),
            google_client_id: None,
            google_client_secret: None,
            github_client_id: None,
            github_client_secret: None,
            smtp_host: None,
            smtp_port: None,
            smtp_username: None,
            smtp_password: None,
            smtp_from: None,
            razorpay_key_id: None,
            razorpay_key_secret: None,
            razorpay_webhook_secret: None,
            paypal_client_id: None,
            paypal_client_secret: None,
            paypal_webhook_id: None,
            vcn_api_url: "https://vcn.example.com".to_string(),
            vcn_api_key: None,
            api_base_url: "http://localhost:3000".to_string(),
            frontend_url: "http://localhost:5173".to_string(),
            geoip_db_path: None,
            searxng_url: "http://localhost:8888".to_string(),
            investigation_engine_url: "http://investigation-engine:8000".to_string(),
            rate_limit_free: 50,
            rate_limit_premium: 5000,
            api_keys: None,
            trusted_proxies: vec![],
            cors_origins: None,
        };

        let rate_config = RateLimitConfig::from(&config);

        assert_eq!(rate_config.free_requests_per_window, 50);
        assert_eq!(rate_config.premium_requests_per_window, 5000);
        assert_eq!(rate_config.window_duration, Duration::from_secs(3600));
    }

    #[test]
    fn test_rate_limiter_state_creation() {
        let config = Config {
            host: "0.0.0.0".to_string(),
            port: 3000,
            database_url: "sqlite:data/test.db".to_string(),
            jwt_secret: "test-secret".to_string(),
            jwt_expiry_secs: 86400,
            gotrue_url: "http://localhost:9999".to_string(),
            google_client_id: None,
            google_client_secret: None,
            github_client_id: None,
            github_client_secret: None,
            smtp_host: None,
            smtp_port: None,
            smtp_username: None,
            smtp_password: None,
            smtp_from: None,
            razorpay_key_id: None,
            razorpay_key_secret: None,
            razorpay_webhook_secret: None,
            paypal_client_id: None,
            paypal_client_secret: None,
            paypal_webhook_id: None,
            vcn_api_url: "https://vcn.example.com".to_string(),
            vcn_api_key: None,
            api_base_url: "http://localhost:3000".to_string(),
            frontend_url: "http://localhost:5173".to_string(),
            geoip_db_path: None,
            searxng_url: "http://localhost:8888".to_string(),
            investigation_engine_url: "http://investigation-engine:8000".to_string(),
            rate_limit_free: 100,
            rate_limit_premium: 10000,
            api_keys: Some(vec!["key1".to_string(), "key2".to_string()]),
            trusted_proxies: vec![],
            cors_origins: None,
        };

        let state = RateLimiterState::new(&config);

        assert!(state.valid_api_keys.is_some());
        assert_eq!(state.valid_api_keys.as_ref().unwrap().len(), 2);
    }

    #[test]
    fn test_rate_limiter_state_no_api_keys() {
        let config = Config {
            host: "0.0.0.0".to_string(),
            port: 3000,
            database_url: "sqlite:data/test.db".to_string(),
            jwt_secret: "test-secret".to_string(),
            jwt_expiry_secs: 86400,
            gotrue_url: "http://localhost:9999".to_string(),
            google_client_id: None,
            google_client_secret: None,
            github_client_id: None,
            github_client_secret: None,
            smtp_host: None,
            smtp_port: None,
            smtp_username: None,
            smtp_password: None,
            smtp_from: None,
            razorpay_key_id: None,
            razorpay_key_secret: None,
            razorpay_webhook_secret: None,
            paypal_client_id: None,
            paypal_client_secret: None,
            paypal_webhook_id: None,
            vcn_api_url: "https://vcn.example.com".to_string(),
            vcn_api_key: None,
            api_base_url: "http://localhost:3000".to_string(),
            frontend_url: "http://localhost:5173".to_string(),
            geoip_db_path: None,
            searxng_url: "http://localhost:8888".to_string(),
            investigation_engine_url: "http://investigation-engine:8000".to_string(),
            rate_limit_free: 100,
            rate_limit_premium: 10000,
            api_keys: None,
            trusted_proxies: vec![],
            cors_origins: None,
        };

        let state = RateLimiterState::new(&config);

        assert!(state.valid_api_keys.is_none());
    }
}
