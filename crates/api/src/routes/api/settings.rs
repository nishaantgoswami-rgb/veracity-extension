//! Settings routes: /api/settings/* and /api/llm/*

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use super::{RouteError, RouteResult};
use crate::AppState;
use veracity_service::types::{LlmConnectionStatus, LlmSettings, OllamaStatus, SearxngStatus};

pub fn router() -> Router<AppState> {
    Router::new()
        // SearXNG settings
        .route(
            "/settings/searxng",
            get(get_searxng_url).post(set_searxng_url),
        )
        .route("/settings/searxng/test", post(test_searxng_connection))
        // LLM settings
        .route(
            "/settings/llm",
            get(get_llm_settings).post(set_llm_settings),
        )
        .route(
            "/settings/llm/model",
            get(get_llm_model).post(set_llm_model),
        )
        // LLM status/test (also accessible under /api/llm/*)
        .route("/llm/status", get(check_llm_status))
        .route("/llm/test", post(test_llm_connection))
        .route("/llm/models", get(get_models))
}

async fn get_searxng_url(State(state): State<AppState>) -> RouteResult<Option<String>> {
    veracity_service::settings::get_searxng_url(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct SetSearxngUrlBody {
    url: String,
}

async fn set_searxng_url(
    State(state): State<AppState>,
    Json(body): Json<SetSearxngUrlBody>,
) -> RouteResult<bool> {
    let path = state.settings_path.clone();
    let persist = move |settings: &veracity_service::state::AppSettings| {
        crate::save_settings(settings, &path)
    };
    veracity_service::settings::set_searxng_url(&state.service, &body.url, Some(&persist))
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct TestSearxngBody {
    url: String,
}

async fn test_searxng_connection(Json(body): Json<TestSearxngBody>) -> RouteResult<SearxngStatus> {
    veracity_service::settings::test_searxng_connection(&body.url)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn get_llm_settings(State(state): State<AppState>) -> RouteResult<LlmSettings> {
    veracity_service::settings::get_llm_settings(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct SetLlmSettingsBody {
    provider: String,
    endpoint: String,
    api_key: Option<String>,
    model: String,
}

async fn set_llm_settings(
    State(state): State<AppState>,
    Json(body): Json<SetLlmSettingsBody>,
) -> RouteResult<bool> {
    let path = state.settings_path.clone();
    let persist = move |settings: &veracity_service::state::AppSettings| {
        crate::save_settings(settings, &path)
    };
    veracity_service::settings::set_llm_settings(
        &state.service,
        &body.provider,
        &body.endpoint,
        body.api_key.as_deref(),
        &body.model,
        Some(&persist),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn get_llm_model(State(state): State<AppState>) -> RouteResult<String> {
    veracity_service::settings::get_llm_model(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct SetLlmModelBody {
    model: String,
}

async fn set_llm_model(
    State(state): State<AppState>,
    Json(body): Json<SetLlmModelBody>,
) -> RouteResult<bool> {
    let path = state.settings_path.clone();
    let persist = move |settings: &veracity_service::state::AppSettings| {
        crate::save_settings(settings, &path)
    };
    veracity_service::settings::set_llm_model(&state.service, &body.model, Some(&persist))
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn check_llm_status(State(state): State<AppState>) -> RouteResult<OllamaStatus> {
    veracity_service::settings::check_llm_status(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct TestLlmBody {
    provider: String,
    endpoint: String,
    api_key: Option<String>,
}

async fn test_llm_connection(Json(body): Json<TestLlmBody>) -> RouteResult<LlmConnectionStatus> {
    veracity_service::settings::test_llm_connection(
        &body.provider,
        &body.endpoint,
        body.api_key.as_deref(),
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn get_models(State(state): State<AppState>) -> RouteResult<Vec<String>> {
    veracity_service::settings::get_models(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
