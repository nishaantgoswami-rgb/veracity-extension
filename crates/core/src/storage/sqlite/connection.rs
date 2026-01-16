//! Database connection pool management for SQLite.

use std::path::Path;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::{Pool, Sqlite};

use crate::CoreResult;

/// SQLite connection pool wrapper.
#[derive(Clone)]
pub struct SqlitePool {
    pool: Pool<Sqlite>,
}

impl SqlitePool {
    /// Create a new connection pool from an existing SQLite database file.
    ///
    /// # Arguments
    /// * `path` - Path to the SQLite database file
    ///
    /// # Errors
    /// Returns an error if the connection cannot be established.
    pub async fn connect(path: impl AsRef<Path>) -> CoreResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to connect to database: {e}"))
            })?;

        let db = Self { pool };
        db.initialize().await?;
        Ok(db)
    }

    /// Create an in-memory database (useful for testing).
    ///
    /// # Errors
    /// Returns an error if the connection cannot be established.
    pub async fn in_memory() -> CoreResult<Self> {
        let options = SqliteConnectOptions::new()
            .filename(":memory:")
            .create_if_missing(true)
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(|e| {
                crate::CoreError::Storage(format!("Failed to create in-memory database: {e}"))
            })?;

        let db = Self { pool };
        db.initialize().await?;
        Ok(db)
    }

    /// Initialize the database schema.
    async fn initialize(&self) -> CoreResult<()> {
        let schema = include_str!("schema.sql");
        sqlx::raw_sql(schema)
            .execute(&self.pool)
            .await
            .map_err(|e| crate::CoreError::Storage(format!("Failed to initialize schema: {e}")))?;

        // Run migrations for existing databases
        self.run_migrations().await?;

        Ok(())
    }

    /// Run database migrations for schema updates.
    async fn run_migrations(&self) -> CoreResult<()> {
        // Migration: Add subscription_type column if it doesn't exist
        // This handles databases created before this column was added
        let migration = r#"
            ALTER TABLE subscriptions ADD COLUMN subscription_type TEXT NOT NULL DEFAULT 'rss';
        "#;

        // SQLite will error if column already exists, which is fine
        let _ = sqlx::raw_sql(migration).execute(&self.pool).await;

        Ok(())
    }

    /// Get a reference to the underlying connection pool.
    pub fn pool(&self) -> &Pool<Sqlite> {
        &self.pool
    }

    /// Close the database connection pool.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_in_memory_connection() {
        let pool = SqlitePool::in_memory()
            .await
            .expect("Failed to create in-memory pool");
        assert!(!pool.pool().is_closed());
        pool.close().await;
    }
}
