//! Catalog routes: /api/catalog/*

use axum::{
    extract::{Path, Query},
    routing::get,
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_core::CatalogEntry;
use veracity_service::types::CategoryInfo;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/catalog/search", get(search_feeds))
        .route("/catalog/featured", get(get_featured_feeds))
        .route("/catalog/categories", get(get_categories))
        .route("/catalog/category/{category}", get(get_feeds_by_category))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

async fn search_feeds(
    Query(q): Query<SearchQuery>,
) -> RouteResult<Vec<CatalogEntry>> {
    veracity_service::discovery::search_feeds(&q.q)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn get_featured_feeds() -> RouteResult<Vec<CatalogEntry>> {
    veracity_service::discovery::get_featured_feeds()
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn get_categories() -> RouteResult<Vec<CategoryInfo>> {
    veracity_service::discovery::get_categories()
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn get_feeds_by_category(
    Path(category): Path<String>,
) -> RouteResult<Vec<CatalogEntry>> {
    veracity_service::discovery::get_feeds_by_category(&category)
        .await
        .map(Json)
        .map_err(RouteError::from)
}
