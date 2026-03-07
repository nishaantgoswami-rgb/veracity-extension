//! Authentication routes - OAuth and magic link.

use axum::{
    extract::{Query, State},
    response::Redirect,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};

use crate::auth::{generate_token, hash_token, Claims, TokenResponse};
use crate::db::NewUser;
use crate::error::{ApiError, ApiResult};
use crate::services::oauth;
use crate::AppState;

/// OAuth callback query parameters.
#[derive(Debug, Deserialize)]
pub struct OAuthCallback {
    pub code: String,
    #[allow(dead_code)]
    pub state: Option<String>,
}

/// Magic link request.
#[derive(Debug, Deserialize)]
pub struct MagicLinkRequest {
    pub email: String,
}

/// Magic link verification.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct MagicLinkVerify {
    pub token: String,
}

/// Refresh token request.
#[derive(Debug, Deserialize)]
pub struct RefreshTokenRequest {
    pub refresh_token: String,
}

/// Auth providers response.
#[derive(Debug, Serialize)]
pub struct AuthProvidersResponse {
    pub google: bool,
    pub github: bool,
    pub email: bool,
}

/// User info included in auth response.
#[derive(Debug, Serialize)]
pub struct AuthUserInfo {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub plan: String,
}

/// Full auth response with tokens and user info.
#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub refresh_token: String,
    pub user: AuthUserInfo,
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

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}/auth/google/callback&response_type=code&scope=email%20profile&access_type=offline",
        state.config.google_client_id.as_ref().unwrap(),
        state.config.api_base_url
    );

    Ok(Json(serde_json::json!({ "url": auth_url })))
}

/// GET /auth/google/callback - Google OAuth callback.
/// Redirects to frontend with tokens in URL params.
async fn google_callback(
    State(state): State<AppState>,
    Query(params): Query<OAuthCallback>,
) -> Result<Redirect, Redirect> {
    let frontend_url = &state.config.frontend_url;

    // Helper to create error redirect
    let error_redirect = |msg: &str| {
        Redirect::to(&format!(
            "{}?error={}",
            frontend_url,
            urlencoding::encode(msg)
        ))
    };

    if !state.config.has_google_oauth() {
        return Err(error_redirect("Google OAuth not configured"));
    }

    let redirect_uri = format!("{}/auth/google/callback", state.config.api_base_url);

    // Exchange code for tokens
    let token_response = match oauth::exchange_google_code(
        &state.http_client,
        state.config.google_client_id.as_ref().unwrap(),
        state.config.google_client_secret.as_ref().unwrap(),
        &params.code,
        &redirect_uri,
    )
    .await
    {
        Ok(t) => t,
        Err(e) => return Err(error_redirect(&format!("Google OAuth failed: {}", e))),
    };

    // Fetch user info
    let user_info =
        match oauth::fetch_google_user_info(&state.http_client, &token_response.access_token).await
        {
            Ok(u) => u,
            Err(e) => return Err(error_redirect(&format!("Failed to fetch user info: {}", e))),
        };

    // Find or create user
    let user = match state.db.find_user_by_oauth("google", &user_info.id).await {
        Ok(Some(user)) => {
            // Update user info if changed
            let _ = state
                .db
                .update_user(
                    &user.id,
                    user_info.name.as_deref(),
                    user_info.picture.as_deref(),
                )
                .await;
            match state.db.find_user_by_id(&user.id).await {
                Ok(Some(u)) => u,
                _ => return Err(error_redirect("Failed to load user")),
            }
        }
        Ok(None) => {
            // Check if user exists with same email
            match state.db.find_user_by_email(&user_info.email).await {
                Ok(Some(existing)) => {
                    tracing::warn!(
                        "Linking Google account to existing email user: {}",
                        existing.id
                    );
                    existing
                }
                Ok(None) => {
                    // Create new user
                    match state
                        .db
                        .create_user(&NewUser {
                            email: user_info.email.clone(),
                            name: user_info.name,
                            avatar_url: user_info.picture,
                            oauth_provider: Some("google".to_string()),
                            oauth_id: Some(user_info.id),
                        })
                        .await
                    {
                        Ok(u) => u,
                        Err(e) => {
                            return Err(error_redirect(&format!("Failed to create user: {}", e)))
                        }
                    }
                }
                Err(e) => return Err(error_redirect(&format!("Database error: {}", e))),
            }
        }
        Err(e) => return Err(error_redirect(&format!("Database error: {}", e))),
    };

    // Get user's subscription plan
    let plan = match state.db.get_subscription(&user.id).await {
        Ok(Some(s)) => s.plan,
        Ok(None) => "free".to_string(),
        Err(_) => "free".to_string(),
    };

    // Generate tokens and redirect
    issue_tokens_redirect(&state, &user, &plan, frontend_url).await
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
/// Redirects to frontend with tokens in URL params.
async fn github_callback(
    State(state): State<AppState>,
    Query(params): Query<OAuthCallback>,
) -> Result<Redirect, Redirect> {
    let frontend_url = &state.config.frontend_url;

    // Helper to create error redirect
    let error_redirect = |msg: &str| {
        Redirect::to(&format!(
            "{}?error={}",
            frontend_url,
            urlencoding::encode(msg)
        ))
    };

    if !state.config.has_github_oauth() {
        return Err(error_redirect("GitHub OAuth not configured"));
    }

    // Exchange code for tokens
    let token_response = match oauth::exchange_github_code(
        &state.http_client,
        state.config.github_client_id.as_ref().unwrap(),
        state.config.github_client_secret.as_ref().unwrap(),
        &params.code,
    )
    .await
    {
        Ok(t) => t,
        Err(e) => return Err(error_redirect(&format!("GitHub OAuth failed: {}", e))),
    };

    // Fetch user info
    let user_info =
        match oauth::fetch_github_user_info(&state.http_client, &token_response.access_token).await
        {
            Ok(u) => u,
            Err(e) => return Err(error_redirect(&format!("Failed to fetch user info: {}", e))),
        };

    // Get email (might need separate API call if not public)
    let email = match user_info.email {
        Some(email) => email,
        None => {
            match oauth::fetch_github_primary_email(
                &state.http_client,
                &token_response.access_token,
            )
            .await
            {
                Ok(e) => e,
                Err(e) => {
                    return Err(error_redirect(&format!(
                        "Failed to fetch GitHub email: {}",
                        e
                    )))
                }
            }
        }
    };

    let oauth_id = user_info.id.to_string();

    // Find or create user
    let user = match state.db.find_user_by_oauth("github", &oauth_id).await {
        Ok(Some(user)) => {
            // Update user info if changed
            let _ = state
                .db
                .update_user(
                    &user.id,
                    user_info.name.as_deref(),
                    user_info.avatar_url.as_deref(),
                )
                .await;
            match state.db.find_user_by_id(&user.id).await {
                Ok(Some(u)) => u,
                _ => return Err(error_redirect("Failed to load user")),
            }
        }
        Ok(None) => {
            // Check if user exists with same email
            match state.db.find_user_by_email(&email).await {
                Ok(Some(existing)) => {
                    tracing::warn!(
                        "Linking GitHub account to existing email user: {}",
                        existing.id
                    );
                    existing
                }
                Ok(None) => {
                    // Create new user
                    match state
                        .db
                        .create_user(&NewUser {
                            email,
                            name: user_info.name,
                            avatar_url: user_info.avatar_url,
                            oauth_provider: Some("github".to_string()),
                            oauth_id: Some(oauth_id),
                        })
                        .await
                    {
                        Ok(u) => u,
                        Err(e) => {
                            return Err(error_redirect(&format!("Failed to create user: {}", e)))
                        }
                    }
                }
                Err(e) => return Err(error_redirect(&format!("Database error: {}", e))),
            }
        }
        Err(e) => return Err(error_redirect(&format!("Database error: {}", e))),
    };

    // Get user's subscription plan
    let plan = match state.db.get_subscription(&user.id).await {
        Ok(Some(s)) => s.plan,
        Ok(None) => "free".to_string(),
        Err(_) => "free".to_string(),
    };

    // Generate tokens and redirect
    issue_tokens_redirect(&state, &user, &plan, frontend_url).await
}

/// POST /auth/magic-link - Send magic link email.
async fn send_magic_link(
    State(state): State<AppState>,
    Json(req): Json<MagicLinkRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if !state.config.has_email() {
        return Err(ApiError::BadRequest("Email auth not configured".into()));
    }

    // TODO: Generate token, store in DB, send email via lettre
    tracing::info!(email = %req.email, "Magic link requested");

    // Always return success to prevent email enumeration
    Ok(Json(serde_json::json!({
        "message": "If the email exists, a magic link has been sent"
    })))
}

/// POST /auth/magic-link/verify - Verify magic link token.
async fn verify_magic_link(
    State(_state): State<AppState>,
    Json(_req): Json<MagicLinkVerify>,
) -> ApiResult<Json<TokenResponse>> {
    // TODO: Verify token from DB, create session, return JWT
    Err(ApiError::Internal(
        "Magic link verification not implemented".into(),
    ))
}

/// POST /auth/refresh - Refresh access token.
async fn refresh_token(
    State(state): State<AppState>,
    Json(req): Json<RefreshTokenRequest>,
) -> ApiResult<Json<AuthResponse>> {
    // Hash the provided refresh token
    let token_hash = hash_token(&req.refresh_token);

    // Find session by token hash
    let session = state
        .db
        .find_session_by_token_hash(&token_hash)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or_else(|| ApiError::Unauthorized("Invalid or expired refresh token".into()))?;

    // Get user
    let user = state
        .db
        .find_user_by_id(&session.user_id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or_else(|| ApiError::Unauthorized("User not found".into()))?;

    // Get subscription
    let subscription = state
        .db
        .get_subscription(&user.id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let plan = subscription
        .map(|s| s.plan)
        .unwrap_or_else(|| "free".to_string());

    // Delete old session
    state
        .db
        .delete_session(&session.id)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Issue new tokens (refresh token rotation)
    issue_tokens(&state, &user, &plan).await
}

/// POST /auth/logout - Logout (invalidate refresh token).
async fn logout(
    State(_state): State<AppState>,
    // TODO: Extract session from Authorization header
) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Delete session from DB based on current token
    Ok(Json(serde_json::json!({ "message": "Logged out" })))
}

/// Helper to issue access and refresh tokens.
async fn issue_tokens(
    state: &AppState,
    user: &crate::db::User,
    plan: &str,
) -> ApiResult<Json<AuthResponse>> {
    // Generate access token (JWT)
    let claims = Claims::new(&user.id, &user.email, plan, state.config.jwt_expiry_secs);
    let access_token = state
        .jwt_keys
        .encode(&claims)
        .map_err(|e| ApiError::Internal(format!("Failed to generate token: {}", e)))?;

    // Generate refresh token
    let refresh_token = generate_token();
    let refresh_token_hash = hash_token(&refresh_token);

    // Store session
    state
        .db
        .create_session(&user.id, &refresh_token_hash)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(AuthResponse {
        access_token,
        token_type: "Bearer".to_string(),
        expires_in: state.config.jwt_expiry_secs,
        refresh_token,
        user: AuthUserInfo {
            id: user.id.clone(),
            email: user.email.clone(),
            name: user.name.clone(),
            avatar_url: user.avatar_url.clone(),
            plan: plan.to_string(),
        },
    }))
}

/// Helper to issue tokens and redirect to frontend.
async fn issue_tokens_redirect(
    state: &AppState,
    user: &crate::db::User,
    plan: &str,
    frontend_url: &str,
) -> Result<Redirect, Redirect> {
    let error_redirect = |msg: &str| {
        Redirect::to(&format!(
            "{}?error={}",
            frontend_url,
            urlencoding::encode(msg)
        ))
    };

    // Generate access token (JWT)
    let claims = Claims::new(&user.id, &user.email, plan, state.config.jwt_expiry_secs);
    let access_token = match state.jwt_keys.encode(&claims) {
        Ok(t) => t,
        Err(e) => return Err(error_redirect(&format!("Failed to generate token: {}", e))),
    };

    // Generate refresh token
    let refresh_token = generate_token();
    let refresh_token_hash = hash_token(&refresh_token);

    // Store session
    if let Err(e) = state.db.create_session(&user.id, &refresh_token_hash).await {
        return Err(error_redirect(&format!("Failed to create session: {}", e)));
    }

    // Redirect to frontend with tokens
    let redirect_url = format!(
        "{}?access_token={}&refresh_token={}",
        frontend_url,
        urlencoding::encode(&access_token),
        urlencoding::encode(&refresh_token)
    );

    Ok(Redirect::to(&redirect_url))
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
