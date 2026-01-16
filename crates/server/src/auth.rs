//! API authentication and rate limiting middleware.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    extract::{Request, State},
    http::{header, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;
use tokio::sync::RwLock;

use crate::tiers::{Feature, SubscriptionTier, TierRateLimits};
use crate::AppState;

/// Rate limit configuration.
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    /// Requests per window for free tier (no API key)
    pub free_requests_per_window: u32,
    /// Requests per window for premium tier (with valid API key)
    pub premium_requests_per_window: u32,
    /// Window duration
    pub window_duration: Duration,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            free_requests_per_window: 100,              // 100 req/hour for free
            premium_requests_per_window: 10000,         // 10,000 req/hour for premium
            window_duration: Duration::from_secs(3600), // 1 hour window
        }
    }
}

/// Rate limiter state.
#[derive(Debug)]
struct RateLimitEntry {
    count: u32,
    window_start: Instant,
}

/// Shared rate limiter.
#[derive(Debug, Default)]
pub struct RateLimiter {
    /// Rate limits by IP address (for free tier)
    ip_limits: RwLock<HashMap<IpAddr, RateLimitEntry>>,
    /// Rate limits by API key (for premium tier)
    key_limits: RwLock<HashMap<String, RateLimitEntry>>,
    /// Configuration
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

    /// Check rate limit for an IP address (free tier).
    /// Returns (allowed, remaining, reset_in_secs).
    pub async fn check_ip(&self, ip: IpAddr) -> (bool, u32, u64) {
        let mut limits = self.ip_limits.write().await;
        let now = Instant::now();
        let max = self.config.free_requests_per_window;

        let entry = limits.entry(ip).or_insert(RateLimitEntry {
            count: 0,
            window_start: now,
        });

        // Reset window if expired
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

    /// Check rate limit for an API key (premium tier).
    /// Returns (allowed, remaining, reset_in_secs).
    pub async fn check_key(&self, key: &str) -> (bool, u32, u64) {
        let mut limits = self.key_limits.write().await;
        let now = Instant::now();
        let max = self.config.premium_requests_per_window;

        let entry = limits.entry(key.to_string()).or_insert(RateLimitEntry {
            count: 0,
            window_start: now,
        });

        // Reset window if expired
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

    /// Periodically clean up expired entries to prevent memory growth.
    pub async fn cleanup(&self) {
        let now = Instant::now();
        let window = self.config.window_duration;

        {
            let mut ip_limits = self.ip_limits.write().await;
            ip_limits.retain(|_, entry| now.duration_since(entry.window_start) < window * 2);
        }

        {
            let mut key_limits = self.key_limits.write().await;
            key_limits.retain(|_, entry| now.duration_since(entry.window_start) < window * 2);
        }
    }
}

/// Error response for auth failures.
#[derive(Serialize)]
struct AuthErrorResponse {
    error: String,
    code: String,
}

/// Extract client IP from request (considers X-Forwarded-For for reverse proxies).
fn extract_client_ip(req: &Request) -> Option<IpAddr> {
    // Try X-Forwarded-For first (for reverse proxy setups like Caddy)
    if let Some(forwarded) = req.headers().get("x-forwarded-for") {
        if let Ok(value) = forwarded.to_str() {
            // Take the first IP in the chain (original client)
            if let Some(first_ip) = value.split(',').next() {
                if let Ok(ip) = first_ip.trim().parse() {
                    return Some(ip);
                }
            }
        }
    }

    // Fall back to X-Real-IP
    if let Some(real_ip) = req.headers().get("x-real-ip") {
        if let Ok(value) = real_ip.to_str() {
            if let Ok(ip) = value.trim().parse() {
                return Some(ip);
            }
        }
    }

    // Could also check connection info, but that's more complex with axum
    // For now, default to localhost if we can't determine
    None
}

/// Extract API key from request headers.
fn extract_api_key(req: &Request) -> Option<String> {
    // Check X-API-Key header
    if let Some(key) = req.headers().get("x-api-key") {
        if let Ok(value) = key.to_str() {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }

    // Also check Authorization: Bearer <key>
    if let Some(auth) = req.headers().get(header::AUTHORIZATION) {
        if let Ok(value) = auth.to_str() {
            if let Some(key) = value.strip_prefix("Bearer ") {
                if !key.is_empty() {
                    return Some(key.to_string());
                }
            }
        }
    }

    None
}

/// Rate limiting middleware for public endpoints.
/// Allows free tier with rate limits, premium tier with higher limits.
pub async fn rate_limit_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let api_key = extract_api_key(&req);
    let client_ip = extract_client_ip(&req).unwrap_or(IpAddr::from([127, 0, 0, 1]));

    let (allowed, remaining, reset) = if let Some(ref key) = api_key {
        // Validate key
        if let Some(ref valid_keys) = state.config.api_keys {
            if valid_keys.iter().any(|k| k == key) {
                // Premium tier
                state.rate_limiter.check_key(key).await
            } else {
                // Invalid key - reject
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
            // No keys configured, treat as free tier
            state.rate_limiter.check_ip(client_ip).await
        }
    } else {
        // Free tier
        state.rate_limiter.check_ip(client_ip).await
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

    // Add rate limit headers to response
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(
        "X-RateLimit-Remaining",
        remaining.to_string().parse().unwrap(),
    );
    headers.insert("X-RateLimit-Reset", reset.to_string().parse().unwrap());

    response
}

/// Authentication middleware for admin endpoints.
/// Requires a valid API key.
pub async fn require_api_key(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let api_key = extract_api_key(&req);

    match api_key {
        Some(key) => {
            if let Some(ref valid_keys) = state.config.api_keys {
                if valid_keys.iter().any(|k| k == &key) {
                    // Valid key - proceed
                    next.run(req).await
                } else {
                    // Invalid key
                    (
                        StatusCode::UNAUTHORIZED,
                        Json(AuthErrorResponse {
                            error: "Invalid API key".to_string(),
                            code: "INVALID_API_KEY".to_string(),
                        }),
                    )
                        .into_response()
                }
            } else {
                // No keys configured - allow (for backwards compatibility)
                next.run(req).await
            }
        }
        None => {
            // No key provided
            (
                StatusCode::UNAUTHORIZED,
                Json(AuthErrorResponse {
                    error: "API key required".to_string(),
                    code: "API_KEY_REQUIRED".to_string(),
                }),
            )
                .into_response()
        }
    }
}

/// Spawn a background task to periodically clean up rate limiter.
pub fn spawn_cleanup_task(rate_limiter: Arc<RateLimiter>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300)); // Every 5 minutes
        loop {
            interval.tick().await;
            rate_limiter.cleanup().await;
        }
    });
}

// ============================================================================
// Tier-Based Feature Gating
// ============================================================================

/// Determines the subscription tier for a request based on API key or session.
///
/// Current implementation:
/// - No API key → Anonymous
/// - Valid API key → Premium (for now, until we have user database)
///
/// Future: This will look up user tier from database based on authenticated session.
#[allow(dead_code)] // Will be used when feature-gated routes are added
pub fn determine_tier(state: &AppState, req: &Request) -> SubscriptionTier {
    let api_key = extract_api_key(req);

    match api_key {
        Some(key) => {
            if let Some(ref valid_keys) = state.config.api_keys {
                if valid_keys.iter().any(|k| k == &key) {
                    // Valid API key - for now, all API keys are Premium
                    // TODO: Look up tier from user database
                    SubscriptionTier::Premium
                } else {
                    // Invalid key - treat as anonymous
                    SubscriptionTier::Anonymous
                }
            } else {
                // No keys configured - treat as anonymous
                SubscriptionTier::Anonymous
            }
        }
        None => {
            // No API key - anonymous
            // TODO: Check for session cookie/JWT for logged-in free users
            SubscriptionTier::Anonymous
        }
    }
}

/// Error response for feature access denial.
#[allow(dead_code)] // Will be used when feature-gated routes are added
#[derive(Serialize)]
pub struct FeatureGateError {
    pub error: String,
    pub code: String,
    pub required_tier: String,
    pub current_tier: String,
    pub upgrade_url: Option<String>,
}

/// Middleware factory that requires a specific feature.
///
/// Usage:
/// ```ignore
/// .layer(middleware::from_fn_with_state(
///     state.clone(),
///     |state, req, next| require_feature(Feature::VideoForensics, state, req, next),
/// ))
/// ```
#[allow(dead_code)] // Will be used when feature-gated routes are added
pub async fn require_feature_middleware(
    feature: Feature,
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let tier = determine_tier(&state, &req);

    if tier.can_access(feature) {
        next.run(req).await
    } else {
        let required = feature.minimum_tier();
        (
            StatusCode::FORBIDDEN,
            Json(FeatureGateError {
                error: format!(
                    "This feature requires {} tier. {}",
                    required.display_name(),
                    feature.description()
                ),
                code: "FEATURE_REQUIRES_UPGRADE".to_string(),
                required_tier: required.display_name().to_string(),
                current_tier: tier.display_name().to_string(),
                upgrade_url: Some("https://veracity.life/pricing".to_string()),
            }),
        )
            .into_response()
    }
}

/// Helper to create a feature-gating middleware for a specific feature.
///
/// Example:
/// ```ignore
/// let video_routes = Router::new()
///     .route("/v1/video/analyze", post(analyze_video))
///     .layer(middleware::from_fn_with_state(
///         state.clone(),
///         feature_gate(Feature::VideoForensics),
///     ));
/// ```
#[allow(dead_code)] // Will be used when feature-gated routes are added
pub fn feature_gate(
    feature: Feature,
) -> impl Fn(
    State<AppState>,
    Request,
    Next,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Response> + Send>>
       + Clone
       + Send
       + 'static {
    move |state, req, next| {
        let feature = feature;
        Box::pin(async move { require_feature_middleware(feature, state, req, next).await })
    }
}

/// Get the tier-specific rate limits for a request.
#[allow(dead_code)] // Will be used when tier-based rate limiting is implemented
pub fn get_tier_rate_limits(state: &AppState, req: &Request) -> TierRateLimits {
    let tier = determine_tier(state, req);
    TierRateLimits::for_tier(tier)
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

        // First 3 requests should succeed
        let (allowed, remaining, _) = limiter.check_ip(ip).await;
        assert!(allowed);
        assert_eq!(remaining, 2);

        let (allowed, remaining, _) = limiter.check_ip(ip).await;
        assert!(allowed);
        assert_eq!(remaining, 1);

        let (allowed, remaining, _) = limiter.check_ip(ip).await;
        assert!(allowed);
        assert_eq!(remaining, 0);

        // 4th request should fail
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

        // First 5 requests should succeed
        for i in (0..5).rev() {
            let (allowed, remaining, _) = limiter.check_key(key).await;
            assert!(allowed);
            assert_eq!(remaining, i as u32);
        }

        // 6th request should fail
        let (allowed, _, _) = limiter.check_key(key).await;
        assert!(!allowed);
    }

    #[test]
    fn test_tier_rate_limits() {
        let anon_limits = TierRateLimits::for_tier(SubscriptionTier::Anonymous);
        let premium_limits = TierRateLimits::for_tier(SubscriptionTier::Premium);

        assert!(anon_limits.requests_per_hour < premium_limits.requests_per_hour);
        assert_eq!(anon_limits.llm_tokens_per_day, 0);
        assert!(premium_limits.llm_tokens_per_day > 0);
    }

    #[test]
    fn test_feature_access() {
        // Anonymous can view notes
        assert!(SubscriptionTier::Anonymous.can_access(Feature::ViewCommunityNotes));
        // Anonymous cannot submit notes
        assert!(!SubscriptionTier::Anonymous.can_access(Feature::SubmitCommunityNotes));

        // Free can submit notes
        assert!(SubscriptionTier::Free.can_access(Feature::SubmitCommunityNotes));
        // Free cannot use video forensics
        assert!(!SubscriptionTier::Free.can_access(Feature::VideoForensics));

        // Premium can use everything
        assert!(SubscriptionTier::Premium.can_access(Feature::VideoForensics));
        assert!(SubscriptionTier::Premium.can_access(Feature::ApiAccess));
    }
}
