//! Veracity Service Layer
//!
//! Platform-agnostic business logic extracted from Tauri desktop commands.
//! This crate is shared between the desktop app (Tauri) and the web API (Axum).
//!
//! # Architecture
//!
//! Each module contains free functions that take `&ServiceState` (or specific
//! parameters) and return `ServiceResult<T>`. The desktop app wraps these in
//! thin Tauri commands; the web API wraps them in Axum handlers.
//!
//! Streaming operations (discovery, research) use `tokio::mpsc` channels
//! and callbacks instead of Tauri-specific `app.emit()`.

pub mod error;
pub mod state;
pub mod types;

// Service modules
pub mod analysis;
pub mod article;
pub mod community;
pub mod discovery;
pub mod feed;
pub mod llm_utils;
pub mod media;
pub mod monitor;
pub mod provenance;
pub mod read_state;
pub mod settings;
pub mod topic;
pub mod workspace;

// Re-exports for convenience
pub use error::{ServiceError, ServiceResult};
pub use state::{AppSettings, LlmProvider, ServiceState};
