//! API routes.

mod auth;
mod health;
mod subscriptions;
mod sync;
mod users;

use axum::Router;

use crate::AppState;

/// Build the main router with all routes.
pub fn router(state: AppState) -> Router<AppState> {
    Router::new()
        .merge(health::router())
        .nest("/auth", auth::router())
        .nest("/users", users::router())
        .nest("/subscriptions", subscriptions::router())
        .nest("/sync", sync::router())
}
