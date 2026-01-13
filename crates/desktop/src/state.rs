//! Application state management for Veracity desktop.
//!
//! This module manages the shared state that persists across Tauri commands,
//! including the SQLite database connection pool and repositories.

use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::RwLock;
use veracity_core::storage::sqlite::{
    SqliteArticleRepository, SqlitePool, SqliteSubscriptionRepository,
};
use veracity_core::storage::{ArticleRepository, SubscriptionRepository};
use veracity_core::{CoreResult, NoteMatcher};

/// Application state shared across Tauri commands.
///
/// This is managed by Tauri and accessible via the `State` extractor in commands.
#[allow(dead_code)] // Fields will be used as we implement more features
pub struct AppState {
    /// SQLite connection pool
    pub pool: SqlitePool,
    /// Subscription repository
    pub subscriptions: Arc<dyn SubscriptionRepository>,
    /// Article repository
    pub articles: Arc<dyn ArticleRepository>,
    /// Community Notes matcher (protected by RwLock for async access)
    pub note_matcher: RwLock<NoteMatcher>,
}

impl AppState {
    /// Initialize application state with the given database path.
    ///
    /// Creates the database file if it doesn't exist and runs migrations.
    pub async fn init(db_path: PathBuf) -> CoreResult<Self> {
        tracing::info!(path = ?db_path, "Initializing database");

        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                veracity_core::CoreError::Storage(format!(
                    "Failed to create database directory: {e}"
                ))
            })?;
        }

        // Connect to database (creates if missing, runs schema)
        let pool = SqlitePool::connect(&db_path).await?;

        // Create repositories
        let subscriptions: Arc<dyn SubscriptionRepository> =
            Arc::new(SqliteSubscriptionRepository::new(pool.clone()));
        let articles: Arc<dyn ArticleRepository> =
            Arc::new(SqliteArticleRepository::new(pool.clone()));

        tracing::info!("Database initialized successfully");

        // Initialize empty note matcher (notes loaded separately/on demand)
        let note_matcher = RwLock::new(NoteMatcher::new());

        Ok(Self {
            pool,
            subscriptions,
            articles,
            note_matcher,
        })
    }

    /// Get the default database path for the application.
    ///
    /// On Linux: `~/.local/share/veracity/veracity.db`
    /// On macOS: `~/Library/Application Support/veracity/veracity.db`
    /// On Windows: `%APPDATA%\veracity\veracity.db`
    pub fn default_db_path() -> PathBuf {
        // Use directories crate pattern for cross-platform paths
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("veracity");

        data_dir.join("veracity.db")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn test_state_initialization() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test.db");

        let state = AppState::init(db_path.clone())
            .await
            .expect("Failed to init state");

        // Verify database file was created
        assert!(db_path.exists());

        // Clean up
        state.pool.close().await;
    }
}
