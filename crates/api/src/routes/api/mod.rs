//! Platform API routes under /api/*
//!
//! These routes expose the service layer to web clients via HTTP.

mod analysis;
mod articles;
mod catalog;
mod chat;
mod community_notes;
mod feeds;
mod graph;
mod monitor;
mod provenance;
mod read;
mod research;
mod research_graph;
mod rg_write;
mod search;
mod settings;
mod topics;
mod workspaces;

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Router,
};
use veracity_service::ServiceError;

use crate::AppState;

/// Build the router for all /api/* routes.
pub fn router() -> Router<AppState> {
    Router::new()
        .merge(articles::router())
        .merge(feeds::router())
        .merge(topics::router())
        .merge(analysis::router())
        .merge(provenance::router())
        .merge(community_notes::router())
        .merge(catalog::router())
        .merge(search::router())
        .merge(settings::router())
        .merge(read::router())
        .merge(workspaces::router())
        .merge(research::router())
        .merge(chat::router())
        .merge(monitor::router())
        .merge(graph::router())
        .merge(rg_write::router())
        .merge(research_graph::router())
}

/// Unified API error type for service route handlers.
pub struct RouteError(pub StatusCode, pub String);

impl IntoResponse for RouteError {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

impl From<ServiceError> for RouteError {
    fn from(e: ServiceError) -> Self {
        match &e {
            ServiceError::NotFound(_) => RouteError(StatusCode::NOT_FOUND, e.to_string()),
            ServiceError::InvalidUrl(_) | ServiceError::InvalidInput(_) => {
                RouteError(StatusCode::BAD_REQUEST, e.to_string())
            }
            _ => RouteError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
        }
    }
}

pub type RouteResult<T> = Result<axum::Json<T>, RouteError>;
