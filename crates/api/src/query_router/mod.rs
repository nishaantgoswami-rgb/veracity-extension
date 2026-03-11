//! Query Router Module
//!
//! Decides whether a given query goes to PostgreSQL, TypeDB, or both.

pub mod classifier;
pub mod error;
pub mod typedb_queries;
pub mod typedb_write;
pub mod types;

pub use error::QueryRouterError;
pub use types::*;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub struct QueryRouter {
    config: QueryRouterConfig,
    typedb_available: Arc<AtomicBool>,
}

impl QueryRouter {
    pub fn new(_config: QueryRouterConfig) -> Self {
        todo!("QueryRouter::new() will be implemented in block-4b")
    }

    pub async fn dispatch(&self, _req: QueryRequest) -> QrResult<ApiEnvelope<serde_json::Value>> {
        todo!("QueryRouter::dispatch() will be implemented in block-4c")
    }

    pub fn is_typedb_available(&self) -> bool {
        self.typedb_available
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn config(&self) -> &QueryRouterConfig {
        &self.config
    }
}
