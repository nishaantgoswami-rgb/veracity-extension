//! API routes.

mod admin;
mod auth;
mod health;
mod public;
mod subscriptions;
pub mod api;

use axum::{middleware, Router};

use crate::auth::require_jwt;
use crate::rate_limiter::rate_limit_middleware;
use crate::AppState;

/// Build the main router with all routes.
pub fn router(state: AppState) -> Router<AppState> {
    let rate_limiter = state.rate_limiter.clone();

    Router::new()
        .merge(health::router())
        .merge(
            public::search_router(state.clone()).layer(middleware::from_fn_with_state(
                rate_limiter.clone(),
                rate_limit_middleware,
            )),
        )
        .merge(
            public::notes_router(state.clone()).layer(middleware::from_fn_with_state(
                rate_limiter.clone(),
                rate_limit_middleware,
            )),
        )
        .merge(public::tiers_router(state.clone()))
        .nest("/auth", auth::router())
        .nest("/subscriptions", subscriptions::router())
        .nest(
            "/api",
            api::router().layer(middleware::from_fn_with_state(
                state.clone(),
                require_jwt,
            )),
        )
        .merge(admin::router(state))
}
