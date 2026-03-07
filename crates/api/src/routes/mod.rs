//! API routes.

mod auth;
mod health;
mod public;
mod subscriptions;
mod sync;
mod users;

use axum::Router;

use crate::AppState;

/// Build the main router with all routes.
pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .merge(health::router())
        .merge(public::search_router(state.clone()))
        .merge(public::notes_router(state.clone()))
        .merge(public::tiers_router(state.clone()))
        .nest("/auth", auth::router())
        .nest("/users", users::router())
        .nest("/subscriptions", subscriptions::router())
        .nest("/sync", sync::router())
}
