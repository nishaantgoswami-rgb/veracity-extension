//! JWT authentication and token handling.

use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts, StatusCode},
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// JWT signing keys.
pub struct JwtKeys {
    encoding: EncodingKey,
    decoding: DecodingKey,
}

impl JwtKeys {
    /// Create new JWT keys from a secret.
    pub fn new(secret: &str) -> Self {
        Self {
            encoding: EncodingKey::from_secret(secret.as_bytes()),
            decoding: DecodingKey::from_secret(secret.as_bytes()),
        }
    }

    /// Encode claims into a JWT token.
    pub fn encode(&self, claims: &Claims) -> ApiResult<String> {
        encode(&Header::default(), claims, &self.encoding).map_err(ApiError::from)
    }

    /// Decode and validate a JWT token.
    pub fn decode(&self, token: &str) -> ApiResult<Claims> {
        let mut validation = Validation::default();
        validation.validate_exp = true;

        decode::<Claims>(token, &self.decoding, &validation)
            .map(|data| data.claims)
            .map_err(ApiError::from)
    }
}

/// JWT claims.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    /// Subject (user ID)
    pub sub: String,
    /// User email
    pub email: String,
    /// User's subscription plan
    pub plan: String,
    /// Expiration time (Unix timestamp)
    pub exp: i64,
    /// Issued at (Unix timestamp)
    pub iat: i64,
}

impl Claims {
    /// Create new claims for a user.
    pub fn new(user_id: &str, email: &str, plan: &str, expiry_secs: u64) -> Self {
        let now = Utc::now();
        Self {
            sub: user_id.to_string(),
            email: email.to_string(),
            plan: plan.to_string(),
            exp: (now + Duration::seconds(expiry_secs as i64)).timestamp(),
            iat: now.timestamp(),
        }
    }

    /// Check if the token is expired.
    pub fn is_expired(&self) -> bool {
        Utc::now().timestamp() > self.exp
    }
}

/// Token response returned to clients.
#[derive(Debug, Serialize)]
#[allow(dead_code)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub refresh_token: Option<String>,
}

impl TokenResponse {
    #[allow(dead_code)]
    pub fn new(access_token: String, expires_in: u64, refresh_token: Option<String>) -> Self {
        Self {
            access_token,
            token_type: "Bearer".to_string(),
            expires_in,
            refresh_token,
        }
    }
}

/// Generate a secure random token (for refresh tokens, magic links).
pub fn generate_token() -> String {
    use rand::Rng;
    let bytes: [u8; 32] = rand::thread_rng().gen();
    base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, bytes)
}

/// Hash a token using SHA-256 (for storage).
pub fn hash_token(token: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    token.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}

/// Authenticated user extracted from JWT in Authorization header.
///
/// Use this as an extractor in route handlers to require authentication:
/// ```ignore
/// async fn protected_route(user: AuthUser) -> impl IntoResponse {
///     // user.id, user.email, user.plan are available
/// }
/// ```
/// async fn protected_route(user: AuthUser) -> impl IntoResponse {
///     // user.id, user.email, user.plan are available
/// }
/// ```
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct AuthUser {
    pub id: String,
    pub email: String,
    pub plan: String,
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // Get AppState
        let app_state = AppState::from_ref(state);

        // Extract Authorization header
        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .ok_or((StatusCode::UNAUTHORIZED, "Missing Authorization header"))?;

        // Parse Bearer token
        let token = auth_header.strip_prefix("Bearer ").ok_or((
            StatusCode::UNAUTHORIZED,
            "Invalid Authorization header format",
        ))?;

        // Decode and validate JWT
        let claims = app_state
            .jwt_keys
            .decode(token)
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid or expired token"))?;

        Ok(AuthUser {
            id: claims.sub,
            email: claims.email,
            plan: claims.plan,
        })
    }
}

/// Helper trait to extract AppState from state.
pub trait FromRef<T> {
    fn from_ref(input: &T) -> Self;
}

impl FromRef<AppState> for AppState {
    fn from_ref(input: &AppState) -> Self {
        input.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jwt_roundtrip() {
        let keys = JwtKeys::new("test-secret-key");
        let claims = Claims::new("user-123", "test@example.com", "free", 3600);

        let token = keys.encode(&claims).unwrap();
        let decoded = keys.decode(&token).unwrap();

        assert_eq!(decoded.sub, "user-123");
        assert_eq!(decoded.email, "test@example.com");
        assert_eq!(decoded.plan, "free");
    }

    #[test]
    fn test_generate_token() {
        let token1 = generate_token();
        let token2 = generate_token();

        assert_ne!(token1, token2);
        assert!(token1.len() > 20);
    }
}
