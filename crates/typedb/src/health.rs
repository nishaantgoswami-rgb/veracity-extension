//! Health check and readiness probe for TypeDB.

use serde::Serialize;

use crate::pool::TypeDbPool;

/// Health status of a TypeDB connection.
#[derive(Debug, Clone, Serialize)]
pub struct HealthStatus {
    /// Whether the TypeDB server is reachable.
    pub connected: bool,
    /// Whether the database exists.
    pub database_exists: bool,
    /// Whether the schema is loaded.
    pub schema_loaded: bool,
    /// Latency of the health check in milliseconds.
    pub latency_ms: u64,
}

/// Check TypeDB health. Used by the /health API endpoint.
pub async fn check_health(pool: &TypeDbPool) -> HealthStatus {
    pool.health_check().await.unwrap_or(HealthStatus {
        connected: false,
        database_exists: false,
        schema_loaded: false,
        latency_ms: 0,
    })
}
