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
        self.ensure_migrations_table().await?;

        let migrations = vec![
            (
                1,
                "add_subscription_type",
                "ALTER TABLE subscriptions ADD COLUMN subscription_type TEXT NOT NULL DEFAULT 'rss'",
            ),
            (
                2,
                "add_workspace_template",
                "ALTER TABLE workspaces ADD COLUMN template TEXT",
            ),
            (
                3,
                "add_workspace_status",
                "ALTER TABLE workspaces ADD COLUMN status TEXT NOT NULL DEFAULT 'active'",
            ),
            (
                4,
                "add_workspace_monitoring_enabled",
                "ALTER TABLE workspaces ADD COLUMN monitoring_enabled INTEGER NOT NULL DEFAULT 0",
            ),
            (
                5,
                "add_workspace_type",
                "ALTER TABLE workspaces ADD COLUMN workspace_type TEXT NOT NULL DEFAULT 'research'",
            ),
            (
                6,
                "add_workspace_engine_status",
                "ALTER TABLE workspaces ADD COLUMN engine_status TEXT",
            ),
            (
                7,
                "add_workspace_last_reviewed_at",
                "ALTER TABLE workspaces ADD COLUMN last_reviewed_at TEXT",
            ),
        ];

        for (version, name, sql) in migrations {
            // Check if already applied
            let applied: bool =
                sqlx::query_scalar("SELECT COUNT(*) > 0 FROM schema_migrations WHERE version = ?")
                    .bind(version)
                    .fetch_one(&self.pool)
                    .await
                    .unwrap_or(false);

            if !applied {
                // Try to apply migration, but handle "duplicate column name" gracefully
                let result = sqlx::raw_sql(sql).execute(&self.pool).await;

                match result {
                    Ok(_) => {
                        // Migration succeeded, record it
                    }
                    Err(e) => {
                        // Check if it's a "duplicate column name" error
                        let error_msg = e.to_string();
                        if error_msg.contains("duplicate column name") {
                            // Column already exists, this is fine - just record the migration
                            tracing::info!(
                                version = version,
                                name = name,
                                "Column already exists, migration considered successful"
                            );
                        } else {
                            // Some other error, fail the migration
                            return Err(crate::CoreError::Storage(format!(
                                "Migration {} failed: {}",
                                name, e
                            )));
                        }
                    }
                }

                // Record migration even if column already existed
                sqlx::query("INSERT INTO schema_migrations (version, name) VALUES (?, ?)")
                    .bind(version)
                    .bind(name)
                    .execute(&self.pool)
                    .await
                    .map_err(|e| {
                        crate::CoreError::Storage(format!("Failed to record migration: {}", e))
                    })?;

                tracing::info!(version = version, name = name, "Migration recorded");
            }
        }
        Ok(())
    }

    /// Ensure the migrations tracking table exists.
    async fn ensure_migrations_table(&self) -> CoreResult<()> {
        sqlx::raw_sql(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            )",
        )
        .execute(&self.pool)
        .await
        .map_err(|e| {
            crate::CoreError::Storage(format!("Failed to create migrations table: {}", e))
        })?;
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
