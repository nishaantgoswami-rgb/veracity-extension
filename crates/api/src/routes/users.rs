//! User profile routes.

use axum::{extract::State, routing::get, Json, Router};
use serde::{Deserialize, Serialize};

use crate::auth::AuthUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// User profile response.
#[derive(Debug, Serialize)]
pub struct UserProfile {
    pub id: String,
    pub email: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub plan: String,
    pub created_at: String,
}

/// User profile update request.
#[derive(Debug, Deserialize)]
pub struct UpdateProfile {
    pub name: Option<String>,
}

/// GET /users/me - Get current user's profile.
async fn get_me(State(state): State<AppState>, user: AuthUser) -> ApiResult<Json<UserProfile>> {
    // Fetch user from database
    let db_user = state
        .db
        .find_user_by_id(&user.id.to_string())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?
        .ok_or_else(|| ApiError::NotFound("User not found".into()))?;

    // Get subscription
    let subscription = state
        .db
        .get_subscription(&user.id.to_string())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;
    let plan = subscription
        .map(|s| s.plan)
        .unwrap_or_else(|| "free".to_string());

    Ok(Json(UserProfile {
        id: db_user.id,
        email: db_user.email,
        name: db_user.name,
        avatar_url: db_user.avatar_url,
        plan,
        created_at: db_user.created_at,
    }))
}

/// PUT /users/me - Update current user's profile.
async fn update_me(
    State(state): State<AppState>,
    user: AuthUser,
    Json(update): Json<UpdateProfile>,
) -> ApiResult<Json<UserProfile>> {
    // Update user in database
    state
        .db
        .update_user(&user.id.to_string(), update.name.as_deref(), None)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Re-fetch and return updated profile
    get_me(State(state), user).await
}

/// DELETE /users/me - Delete current user's account.
async fn delete_me(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<serde_json::Value>> {
    // Delete all sessions first
    state
        .db
        .delete_user_sessions(&user.id.to_string())
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    // Delete user (cascades to subscriptions, sources, etc.)
    sqlx::query("DELETE FROM users WHERE id = ?")
        .bind(user.id.to_string())
        .execute(&state.db.pool)
        .await
        .map_err(|e| ApiError::Internal(e.to_string()))?;

    Ok(Json(serde_json::json!({ "message": "Account deleted" })))
}

/// Build user routes.
pub fn router() -> Router<AppState> {
    Router::new().route("/me", get(get_me).put(update_me).delete(delete_me))
}
