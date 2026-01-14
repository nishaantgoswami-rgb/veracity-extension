//! User profile routes.

use axum::{extract::State, routing::get, Json, Router};
use serde::{Deserialize, Serialize};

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
async fn get_me(State(state): State<AppState>) -> ApiResult<Json<UserProfile>> {
    // TODO: Extract user ID from JWT, fetch from DB
    Err(ApiError::Unauthorized("Not authenticated".into()))
}

/// PUT /users/me - Update current user's profile.
async fn update_me(
    State(state): State<AppState>,
    Json(update): Json<UpdateProfile>,
) -> ApiResult<Json<UserProfile>> {
    // TODO: Extract user ID from JWT, update in DB
    Err(ApiError::Unauthorized("Not authenticated".into()))
}

/// DELETE /users/me - Delete current user's account.
async fn delete_me(State(state): State<AppState>) -> ApiResult<Json<serde_json::Value>> {
    // TODO: Extract user ID from JWT, delete user and all associated data
    Err(ApiError::Unauthorized("Not authenticated".into()))
}

/// Build user routes.
pub fn router() -> Router<AppState> {
    Router::new().route("/me", get(get_me).put(update_me).delete(delete_me))
}
