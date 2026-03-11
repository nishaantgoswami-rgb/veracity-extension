//! PostgreSQL connection pool wrapper.
//!
//! Provides a thin wrapper around `sqlx::PgPool` with Veracity-specific
//! error mapping and configuration defaults.

use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use std::str::FromStr;

use crate::CoreResult;

/// Wrapper around a PostgreSQL connection pool.
///
/// Clone is cheap — the inner pool is reference-counted.
#[derive(Clone)]
pub struct PgPool {
    pool: sqlx::PgPool,
}

impl PgPool {
    /// Connect to PostgreSQL using a connection string.
    ///
    /// # Format
    /// `postgresql://user:password@host:port/database`
    ///
    /// # Example
    /// ```no_run
    /// # async fn example() -> Result<(), Box<dyn std::error::Error>> {
    /// use veracity_core::storage::postgres::PgPool;
    /// let pool = PgPool::connect("postgresql://postgres:password@localhost/veracity").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub async fn connect(url: &str) -> CoreResult<Self> {
        let options = PgConnectOptions::from_str(url)
            .map_err(|e| crate::CoreError::Storage(format!("Invalid PostgreSQL URL: {e}")))?;

        let pool = PgPoolOptions::new()
            .max_connections(10)
            .min_connections(1)
            .acquire_timeout(std::time::Duration::from_secs(30))
            .idle_timeout(std::time::Duration::from_secs(600))
            .connect_with(options)
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to connect to PostgreSQL: {e}"))
            })?;

        Ok(Self { pool })
    }

    /// Get a reference to the underlying sqlx pool.
    pub fn pool(&self) -> &sqlx::PgPool {
        &self.pool
    }

    /// Close the connection pool gracefully.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}
