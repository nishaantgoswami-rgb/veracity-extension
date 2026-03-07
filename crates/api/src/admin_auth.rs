//! API key authentication for admin endpoints.

use axum::{
    extract::Request,
    extract::State,
    http::header,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

use crate::AppState;

#[derive(Serialize)]
struct AuthErrorResponse {
    error: String,
    code: String,
}

fn extract_api_key(req: &Request) -> Option<String> {
    if let Some(key) = req.headers().get("x-api-key") {
        if let Ok(value) = key.to_str() {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }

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

pub async fn require_api_key(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let api_key = extract_api_key(&req);

    match api_key {
        Some(key) => {
            if let Some(ref valid_keys) = state.config.api_keys {
                if valid_keys.iter().any(|k| k == &key) {
                    next.run(req).await
                } else {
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
                next.run(req).await
            }
        }
        None => (
            StatusCode::UNAUTHORIZED,
            Json(AuthErrorResponse {
                error: "API key required".to_string(),
                code: "API_KEY_REQUIRED".to_string(),
            }),
        )
            .into_response(),
    }
}
