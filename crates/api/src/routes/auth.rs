//! Authentication routes - OAuth and magic link.

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::auth::TokenResponse;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// OAuth callback query parameters.
#[derive(Debug, Deserialize)]
pub struct OAuthCallback {
    pub code: String,
    pub state: Option<String>,
}

/// Magic link request.
#[derive(Debug, Deserialize)]
pub struct MagicLinkRequest {
    pub email: String,
}

/// Magic link verification.
#[derive(Debug, Deserialize)]
pub struct MagicLinkVerify {
    pub token: String,
}

/// Auth providers response.
#[derive(Debug, Serialize)]
pub struct AuthProvidersResponse {
    pub google: bool,
    pub github: bool,
    pub email: bool,
}

/// GET /auth/providers - List available auth providers.
async fn get_providers(State(state): State<AppState>) -> Json<AuthProvidersResponse> {
    Json(AuthProvidersResponse {
        google: state.config.has_google_oauth(),
        github: state.config.has_github_oauth(),
        email: state.config.has_email(),
    })
}

/// GET /auth/google - Initiate Google OAuth flow.
async fn google_auth(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    if !state.config.has_google_oauth() {
        return Err(ApiError::BadRequest("Google OAuth not configured".into()));
    }

    // TODO: Build OAuth URL and return redirect
    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}/auth/google/callback&response_type=code&scope=email%20profile",
        state.config.google_client_id.as_ref().unwrap(),
        state.config.api_base_url
    );

    Ok(Json(serde_json::json!({ "url": auth_url })))
}

/// GET /auth/google/callback - Google OAuth callback.
async fn google_callback(
    State(state): State<AppState>,
    Query(params): Query<OAuthCallback>,
) -> ApiResult<Json<TokenResponse>> {
    if !state.config.has_google_oauth() {
        return Err(ApiError::BadRequest("Google OAuth not configured".into()));
    }

    // TODO: Exchange code for tokens, fetch user info, create/update user
    // For now, return placeholder
    Err(ApiError::Internal("OAuth callback not implemented".into()))
}

/// GET /auth/github - Initiate GitHub OAuth flow.
async fn github_auth(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    if !state.config.has_github_oauth() {
        return Err(ApiError::BadRequest("GitHub OAuth not configured".into()));
    }

    let auth_url = format!(
        "https://github.com/login/oauth/authorize?client_id={}&redirect_uri={}/auth/github/callback&scope=user:email",
        state.config.github_client_id.as_ref().unwrap(),
        state.config.api_base_url
    );

    Ok(Json(serde_json::json!({ "url": auth_url })))
}

/// GET /auth/github/callback - GitHub OAuth callback.
async fn github_callback(
    State(state): State<AppState>,
    Query(params): Query<OAuthCallback>,
) -> ApiResult<Json<TokenResponse>> {
    if !state.config.has_github_oauth() {
        return Err(ApiError::BadRequest("GitHub OAuth not configured".into()));
    }

    // TODO: Exchange code for tokens, fetch user info, create/update user
    Err(ApiError::Internal("OAuth callback not implemented".into()))
}

/// POST /auth/magic-link - Send magic link email.
async fn send_magic_link(
    State(state): State<AppState>,
    Json(req): Json<MagicLinkRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if !state.config.has_email() {
        return Err(ApiError::BadRequest("Email auth not configured".into()));
    }

    // TODO: Generate token, store in DB, send email
    tracing::info!(email = %req.email, "Magic link requested");

    Ok(Json(serde_json::json!({
        "message": "If the email exists, a magic link has been sent"
    })))
}

/// POST /auth/magic-link/verify - Verify magic link token.
async fn verify_magic_link(
    State(state): State<AppState>,
    Json(req): Json<MagicLinkVerify>,
) -> ApiResult<Json<TokenResponse>> {
    // TODO: Verify token, create session, return JWT
    Err(ApiError::Internal(
        "Magic link verification not implemented".into(),
    ))
}

/// POST /auth/refresh - Refresh access token.
async fn refresh_token(
    State(state): State<AppState>,
    Json(refresh_token): Json<serde_json::Value>,
) -> ApiResult<Json<TokenResponse>> {
    // TODO: Validate refresh token, issue new access token
    Err(ApiError::Internal("Token refresh not implemented".into()))
}

/// POST /auth/logout - Logout (invalidate refresh token).
async fn logout(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Invalidate session/refresh token
    Ok(Json(serde_json::json!({ "message": "Logged out" })))
}

/// Build auth routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/providers", get(get_providers))
        .route("/google", get(google_auth))
        .route("/google/callback", get(google_callback))
        .route("/github", get(github_auth))
        .route("/github/callback", get(github_callback))
        .route("/magic-link", post(send_magic_link))
        .route("/magic-link/verify", post(verify_magic_link))
        .route("/refresh", post(refresh_token))
        .route("/logout", post(logout))
}
