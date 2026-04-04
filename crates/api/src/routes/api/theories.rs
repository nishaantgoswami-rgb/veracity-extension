//! Theory routes: /api/theories/*
//!
//! Proxy endpoints that forward to the Python investigation engine's theory routes.

use axum::{
    extract::{Path, Query, State},
    routing::{get, post, put},
    Json, Router,
};
use serde::Deserialize;

use crate::{auth::AuthUser, AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/theories/{investigation_id}", get(list_theories))
        .route("/theories/{investigation_id}", post(create_theory))
        .route(
            "/theories/{investigation_id}/{theory_id}",
            put(update_theory),
        )
        .route(
            "/theories/{investigation_id}/compare",
            get(compare_theories),
        )
}

/// GET /theories/{investigation_id}
/// Proxies to engine GET /api/v1/investigation/{investigation_id}/theories
async fn list_theories(
    State(state): State<AppState>,
    user: AuthUser,
    Path(investigation_id): Path<String>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/theories",
        engine_url, investigation_id
    );

    let response = state
        .investigation_client
        .get(&url)
        .header("X-User-Id", &user_id)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to reach investigation engine for list theories");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to reach investigation engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error on list theories");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse list theories response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// POST /theories/{investigation_id}
/// Proxies to engine POST /api/v1/investigation/{investigation_id}/theories
/// Forwards body as-is (statement, summary).
async fn create_theory(
    State(state): State<AppState>,
    user: AuthUser,
    Path(investigation_id): Path<String>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/theories",
        engine_url, investigation_id
    );

    let response = state
        .investigation_client
        .post(&url)
        .header("Content-Type", "application/json")
        .header("X-User-Id", &user_id)
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to reach investigation engine for create theory");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to reach investigation engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error on create theory");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse create theory response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// PUT /theories/{investigation_id}/{theory_id}
/// Proxies to engine PUT /api/v1/investigation/{investigation_id}/theories/{theory_id}
/// Forwards body as-is (action + parameters).
async fn update_theory(
    State(state): State<AppState>,
    user: AuthUser,
    Path((investigation_id, theory_id)): Path<(String, String)>,
    Json(body): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/theories/{}",
        engine_url, investigation_id, theory_id
    );

    let response = state
        .investigation_client
        .put(&url)
        .header("Content-Type", "application/json")
        .header("X-User-Id", &user_id)
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to reach investigation engine for update theory");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to reach investigation engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error on update theory");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse update theory response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}

/// Query params for the compare endpoint.
#[derive(Deserialize)]
struct CompareParams {
    a: String,
    b: String,
}

/// GET /theories/{investigation_id}/compare?a={a}&b={b}
/// Proxies to engine GET /api/v1/investigation/{investigation_id}/theories/compare?a={a}&b={b}
async fn compare_theories(
    State(state): State<AppState>,
    user: AuthUser,
    Path(investigation_id): Path<String>,
    Query(params): Query<CompareParams>,
) -> Result<Json<serde_json::Value>, (axum::http::StatusCode, String)> {
    let user_id = user.id.to_string();

    let engine_url = state.config.investigation_engine_url.trim_end_matches('/');
    let url = format!(
        "{}/api/v1/investigation/{}/theories/compare?a={}&b={}",
        engine_url, investigation_id, params.a, params.b
    );

    let response = state
        .investigation_client
        .get(&url)
        .header("X-User-Id", &user_id)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to reach investigation engine for compare theories");
            (
                axum::http::StatusCode::BAD_GATEWAY,
                "Failed to reach investigation engine".to_string(),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Investigation engine error on compare theories");
        return Err((
            axum::http::StatusCode::BAD_GATEWAY,
            "Investigation engine returned error".to_string(),
        ));
    }

    let result: serde_json::Value = response.json().await.map_err(|e| {
        tracing::error!(error = %e, "Failed to parse compare theories response");
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "Failed to parse response".to_string(),
        )
    })?;

    Ok(Json(result))
}
