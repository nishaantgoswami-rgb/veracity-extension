//! JWT authentication — GoTrue (self-hosted Supabase Auth) compatible.
//!
//! GoTrue signs JWTs with HMAC-SHA256 using the `JWT_SECRET` env var.
//! The `sub` claim is the user's UUID. The `role` claim is "authenticated"
//! for logged-in users.

use axum::{
    extract::{FromRequestParts, Request, State},
    http::{header::AUTHORIZATION, request::Parts, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// JWT decoding key (HMAC secret).
pub struct JwtKeys {
    decoding: DecodingKey,
}

impl JwtKeys {
    /// Create new JWT keys from the shared HMAC secret.
    pub fn new(secret: &str) -> Self {
        Self {
            decoding: DecodingKey::from_secret(secret.as_bytes()),
        }
    }

    /// Decode and validate a GoTrue-issued JWT.
    pub fn decode(&self, token: &str) -> ApiResult<GoTrueClaims> {
        let mut validation = Validation::default();
        validation.validate_exp = true;
        // GoTrue sets aud to "authenticated" by default
        validation.validate_aud = false;

        decode::<GoTrueClaims>(token, &self.decoding, &validation)
            .map(|data| data.claims)
            .map_err(ApiError::from)
    }
}

/// JWT claims as issued by GoTrue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoTrueClaims {
    /// Subject — the user's UUID
    pub sub: String,
    /// User email (may be absent for phone-only users)
    pub email: Option<String>,
    /// Role — "authenticated" for logged-in users, "anon" for public tokens
    pub role: Option<String>,
    /// Audience
    pub aud: Option<serde_json::Value>,
    /// Expiration time (Unix timestamp)
    pub exp: i64,
    /// Issued at (Unix timestamp)
    pub iat: i64,
    /// App metadata (plan, provider, etc.)
    pub app_metadata: Option<serde_json::Value>,
    /// User metadata (display name, avatar, etc.)
    pub user_metadata: Option<serde_json::Value>,
}

impl GoTrueClaims {
    /// Extract the user UUID from the `sub` claim.
    pub fn user_id(&self) -> ApiResult<Uuid> {
        Uuid::parse_str(&self.sub)
            .map_err(|_| ApiError::Unauthorized("Invalid user ID in JWT".to_string()))
    }
}

/// Authenticated user extracted from a GoTrue JWT in the Authorization header.
///
/// Use as an extractor in route handlers to require authentication:
/// ```ignore
/// async fn handler(user: AuthUser) -> impl IntoResponse {
///     // user.id  — Uuid
///     // user.email — Option<String>
/// }
/// ```
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: Option<String>,
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
    AppState: FromRef<S>,
{
    type Rejection = (StatusCode, &'static str);

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);

        let auth_header = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|h| h.to_str().ok())
            .ok_or((StatusCode::UNAUTHORIZED, "Missing Authorization header"))?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or((StatusCode::UNAUTHORIZED, "Invalid Authorization header format"))?;

        let claims = app_state
            .jwt_keys
            .decode(token)
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid or expired token"))?;

        let id = claims
            .user_id()
            .map_err(|_| (StatusCode::UNAUTHORIZED, "Invalid user ID in token"))?;

        Ok(AuthUser {
            id,
            email: claims.email,
        })
    }
}

/// JWT middleware error response body.
#[derive(Serialize)]
struct AuthErrorResponse {
    error: String,
    code: String,
}

/// Middleware that requires a valid GoTrue JWT on every request.
///
/// On success it inserts an [`AuthUser`] into the request extensions so that
/// downstream handlers can extract it cheaply without re-decoding the token.
/// On failure it returns a 401 JSON response in the same `{ error, code }`
/// shape used by [`crate::error::ApiError`].
pub async fn require_jwt(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Response {
    let auth_header = req
        .headers()
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer ").map(str::to_owned));

    let token = match auth_header {
        Some(t) => t,
        None => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(AuthErrorResponse {
                    error: "Missing or invalid Authorization header".to_string(),
                    code: "UNAUTHORIZED".to_string(),
                }),
            )
                .into_response();
        }
    };

    let claims = match state.jwt_keys.decode(&token) {
        Ok(c) => c,
        Err(_) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(AuthErrorResponse {
                    error: "Invalid or expired token".to_string(),
                    code: "INVALID_TOKEN".to_string(),
                }),
            )
                .into_response();
        }
    };

    let id = match claims.user_id() {
        Ok(id) => id,
        Err(_) => {
            return (
                StatusCode::UNAUTHORIZED,
                Json(AuthErrorResponse {
                    error: "Invalid user ID in token".to_string(),
                    code: "UNAUTHORIZED".to_string(),
                }),
            )
                .into_response();
        }
    };

    req.extensions_mut().insert(AuthUser {
        id,
        email: claims.email,
    });

    next.run(req).await
}

/// Helper trait to extract AppState from a generic state.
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
    use jsonwebtoken::{encode, EncodingKey, Header};

    fn make_token(secret: &str, sub: &str, exp_offset: i64) -> String {
        #[derive(Serialize)]
        struct TestClaims {
            sub: String,
            email: Option<String>,
            role: Option<String>,
            exp: i64,
            iat: i64,
        }
        let claims = TestClaims {
            sub: sub.to_string(),
            email: Some("test@example.com".to_string()),
            role: Some("authenticated".to_string()),
            exp: chrono::Utc::now().timestamp() + exp_offset,
            iat: chrono::Utc::now().timestamp(),
        };
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .unwrap()
    }

    #[test]
    fn test_decode_valid_gotrue_jwt() {
        let secret = "test-secret";
        let user_id = Uuid::new_v4();
        let token = make_token(secret, &user_id.to_string(), 3600);

        let keys = JwtKeys::new(secret);
        let claims = keys.decode(&token).unwrap();
        assert_eq!(claims.user_id().unwrap(), user_id);
    }

    #[test]
    fn test_decode_expired_jwt() {
        let secret = "test-secret";
        let token = make_token(secret, &Uuid::new_v4().to_string(), -120);

        let keys = JwtKeys::new(secret);
        assert!(keys.decode(&token).is_err());
    }
}
