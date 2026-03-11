//! Article routes: /api/articles/*

use axum::{
    extract::{Path, Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use super::{RouteError, RouteResult};
use crate::AppState;
use veracity_core::{ingestion::WebContentScraper, ContentScraper, ScrapedContent};
use veracity_service::types::{Article, SaveArticleInput};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/articles", get(get_articles).post(save_article))
        .route("/articles/count", get(get_article_count))
        .route("/articles/recent", get(get_recent_articles))
        .route("/articles/search", get(search_articles))
        .route("/articles/by-url", post(get_article_by_url))
        .route("/articles/scrape", post(scrape_article))
        .route("/articles/{id}", get(get_article).delete(delete_article))
}

#[derive(Deserialize)]
struct GetArticlesQuery {
    source_feed: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
}

async fn get_articles(
    State(state): State<AppState>,
    Query(q): Query<GetArticlesQuery>,
) -> RouteResult<Vec<Article>> {
    veracity_service::article::get_articles(
        &state.service,
        q.source_feed.as_deref(),
        q.limit,
        q.offset,
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

async fn save_article(
    State(state): State<AppState>,
    Json(input): Json<SaveArticleInput>,
) -> RouteResult<Article> {
    veracity_service::article::save_article(&state.service, input)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn get_article_count(State(state): State<AppState>) -> RouteResult<usize> {
    veracity_service::article::get_article_count(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct LimitQuery {
    limit: Option<usize>,
}

async fn get_recent_articles(
    State(state): State<AppState>,
    Query(q): Query<LimitQuery>,
) -> RouteResult<Vec<Article>> {
    veracity_service::article::get_recent_articles(&state.service, q.limit)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct SearchQuery {
    query: String,
    limit: Option<usize>,
}

async fn search_articles(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> RouteResult<Vec<Article>> {
    veracity_service::article::search_articles(&state.service, &q.query, q.limit)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct ByUrlBody {
    url: String,
}

async fn get_article_by_url(
    State(state): State<AppState>,
    Json(body): Json<ByUrlBody>,
) -> RouteResult<Option<Article>> {
    veracity_service::article::get_article_by_url(&state.service, &body.url)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct ScrapeBody {
    url: String,
}

async fn scrape_article(Json(body): Json<ScrapeBody>) -> RouteResult<ScrapedContent> {
    let scraper = WebContentScraper::new();
    let parsed_url = url::Url::parse(&body.url).map_err(|e| {
        RouteError(
            axum::http::StatusCode::BAD_REQUEST,
            format!("Invalid URL: {}", e),
        )
    })?;
    scraper
        .scrape(&parsed_url)
        .await
        .map(Json)
        .map_err(|e| RouteError(axum::http::StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

async fn get_article(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<Option<Article>> {
    veracity_service::article::get_article(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn delete_article(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<bool> {
    veracity_service::article::delete_article(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
