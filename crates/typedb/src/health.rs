use serde::Serialize;

use crate::pool::TypeDbPool;

#[derive(Debug, Clone, Serialize)]
pub struct HealthStatus {
    pub connected: bool,
    pub database_exists: bool,
    pub schema_loaded: bool,
    pub latency_ms: u64,
}

pub async fn check_health(pool: &TypeDbPool) -> HealthStatus {
    pool.health_check()
        .await
        .unwrap_or_else(|e| HealthStatus {
            connected: false,
            database_exists: false,
            schema_loaded: false,
            latency_ms: 0,
        })
}
