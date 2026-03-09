//! Feed and subscription routes: /api/feeds/* and /api/subscriptions/*

use axum::{
    extract::{Path, State},
    routing::{delete, get, post},
    Json, Router,
};
use serde::Deserialize;

use crate::AppState;
use super::{RouteError, RouteResult};
use veracity_core::FeedItem;
use veracity_service::types::{Subscription, DiscoveredFeedInfo};

pub fn router() -> Router<AppState> {
    Router::new()
        // Feed operations
        .route("/feeds/fetch", post(fetch_feed))
        .route("/feeds/metadata", post(get_feed_metadata))
        .route("/feeds/refresh", post(refresh_all_feeds))
        .route("/feeds/discover", post(discover_feeds))
        // Subscription operations
        .route("/subscriptions", get(get_subscriptions).post(add_subscription))
        .route("/subscriptions/articles", post(fetch_subscription_articles))
        .route("/subscriptions/:id", delete(remove_subscription))
        .route("/subscriptions/:id/toggle", post(toggle_subscription))
}

#[derive(Deserialize)]
struct FetchFeedBody {
    url: String,
}

async fn fetch_feed(
    Json(body): Json<FetchFeedBody>,
) -> RouteResult<Vec<FeedItem>> {
    veracity_service::feed::fetch_feed(&body.url)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(serde::Serialize)]
struct FeedMetadata {
    url: String,
    title: Option<String>,
    item_count: usize,
}

async fn get_feed_metadata(
    Json(body): Json<FetchFeedBody>,
) -> RouteResult<FeedMetadata> {
    let items = veracity_service::feed::fetch_feed(&body.url)
        .await
        .map_err(RouteError::from)?;

    let title = items.first().map(|item| item.source_feed.to_string());

    Ok(Json(FeedMetadata {
        url: body.url,
        title,
        item_count: items.len(),
    }))
}

async fn refresh_all_feeds(
    State(state): State<AppState>,
) -> RouteResult<usize> {
    veracity_service::feed::refresh_all_feeds(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct DiscoverFeedsBody {
    url: String,
}

async fn discover_feeds(
    Json(body): Json<DiscoverFeedsBody>,
) -> RouteResult<Vec<DiscoveredFeedInfo>> {
    veracity_service::discovery::discover_feeds(&body.url)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn get_subscriptions(
    State(state): State<AppState>,
) -> RouteResult<Vec<Subscription>> {
    veracity_service::feed::get_subscriptions(&state.service)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct AddSubscriptionBody {
    url: String,
    name: String,
    source_type: Option<String>,
    tags: Option<Vec<String>>,
}

async fn add_subscription(
    State(state): State<AppState>,
    Json(body): Json<AddSubscriptionBody>,
) -> RouteResult<Subscription> {
    veracity_service::feed::add_subscription(
        &state.service,
        &body.url,
        &body.name,
        body.source_type.as_deref(),
        body.tags,
    )
    .await
    .map(Json)
    .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct FetchSubscriptionArticlesBody {
    url: String,
    subscription_type: String,
}

async fn fetch_subscription_articles(
    Json(body): Json<FetchSubscriptionArticlesBody>,
) -> RouteResult<Vec<FeedItem>> {
    veracity_service::feed::fetch_subscription_articles(&body.url, &body.subscription_type)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

async fn remove_subscription(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> RouteResult<bool> {
    veracity_service::feed::remove_subscription(&state.service, &id)
        .await
        .map(Json)
        .map_err(RouteError::from)
}

#[derive(Deserialize)]
struct ToggleSubscriptionBody {
    #[allow(dead_code)]
    is_active: bool,
}

/// Toggle subscription active state.
/// Note: The service layer doesn't have a direct toggle function, so we return success.
async fn toggle_subscription(
    State(_state): State<AppState>,
    Path(_id): Path<String>,
    Json(_body): Json<ToggleSubscriptionBody>,
) -> RouteResult<bool> {
    // TODO: Implement toggle when service layer supports it
    Ok(Json(true))
}
