//! Application state management for Veracity desktop.
//!
//! This module wraps the platform-agnostic `ServiceState` from
//! `veracity-service` with desktop-specific concerns (SQLite pool,
//! ready flag, disk-based settings persistence).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::RwLock;
use veracity_core::storage::sqlite::{
    SqliteArticleRepository, SqliteClaimRepository, SqliteEvidenceChainRepository,
    SqliteMediaRepository, SqlitePool, SqliteSubscriptionRepository, SqliteTopicRepository,
};
use veracity_core::storage::{ArticleRepository, ClaimRepository, EvidenceChainRepository, MediaRepository, SubscriptionRepository, TopicRepository};
use veracity_core::{CoreResult, NoteMatcher};

// Re-export service types so existing `crate::state::LlmProvider` paths still work
pub use veracity_service::state::{AppSettings, DEFAULT_CN_API_URL};
pub use veracity_service::ServiceState;

/// Settings file name.
const SETTINGS_FILE: &str = "settings.json";

/// Desktop-specific extensions for AppSettings (disk persistence).
pub trait DesktopSettings {
    /// Get the settings file path.
    fn settings_path() -> PathBuf;
    /// Load settings from disk, or return defaults.
    fn load() -> AppSettings;
    /// Save settings to disk.
    fn save_to_disk(&self) -> std::io::Result<()>;
}

impl DesktopSettings for AppSettings {
    fn settings_path() -> PathBuf {
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("veracity");
        data_dir.join(SETTINGS_FILE)
    }

    fn load() -> AppSettings {
        let path = Self::settings_path();
        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(contents) => match serde_json::from_str(&contents) {
                    Ok(settings) => {
                        tracing::info!(?path, "Loaded settings from disk");
                        return settings;
                    }
                    Err(e) => {
                        tracing::warn!(?path, error = %e, "Failed to parse settings, using defaults");
                    }
                },
                Err(e) => {
                    tracing::warn!(?path, error = %e, "Failed to read settings file");
                }
            }
        }
        AppSettings::default()
    }

    fn save_to_disk(&self) -> std::io::Result<()> {
        let path = Self::settings_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let contents = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&path, contents)?;
        tracing::info!(?path, "Saved settings to disk");
        Ok(())
    }
}

/// Application state shared across Tauri commands.
///
/// Wraps the platform-agnostic `ServiceState` and adds desktop-specific
/// concerns (SQLite pool, startup ready flag).
///
/// Uses `Deref` to `ServiceState` so that `state.articles`, `state.settings`,
/// etc. still work throughout `commands.rs` without changes.
#[allow(dead_code)]
pub struct AppState {
    /// SQLite connection pool (desktop-specific, for raw SQL queries like read_state)
    pub pool: SqlitePool,
    /// Platform-agnostic service state (repositories, settings, http_client)
    pub service: ServiceState,
    /// Ready flag for startup race condition protection
    pub ready: Arc<AtomicBool>,
}

impl std::ops::Deref for AppState {
    type Target = ServiceState;
    fn deref(&self) -> &ServiceState {
        &self.service
    }
}

impl AppState {
    /// Check if the state is ready (database initialized)
    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }

    /// Mark the state as ready
    pub fn mark_ready(&self) {
        self.ready.store(true, Ordering::SeqCst);
    }

    /// Initialize application state with the given database path.
    pub async fn init(db_path: PathBuf) -> CoreResult<Self> {
        Self::init_with_cn_api(db_path, DEFAULT_CN_API_URL.to_string()).await
    }

    /// Initialize application state with custom CN API URL.
    pub async fn init_with_cn_api(db_path: PathBuf, cn_api_url: String) -> CoreResult<Self> {
        tracing::info!(path = ?db_path, cn_api = %cn_api_url, "Initializing application state");

        // Ensure parent directory exists
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                veracity_core::CoreError::Storage(format!(
                    "Failed to create database directory: {e}"
                ))
            })?;
        }

        // Connect to database
        let pool = SqlitePool::connect(&db_path).await?;

        // Create repositories as trait objects
        let subscriptions: Arc<dyn SubscriptionRepository> =
            Arc::new(SqliteSubscriptionRepository::new(pool.clone()));
        let articles: Arc<dyn ArticleRepository> =
            Arc::new(SqliteArticleRepository::new(pool.clone()));
        let topics: Arc<dyn TopicRepository> =
            Arc::new(SqliteTopicRepository::new(pool.clone()));
        let media: Arc<dyn MediaRepository> =
            Arc::new(SqliteMediaRepository::new(pool.clone()));
        let claims: Arc<dyn ClaimRepository> =
            Arc::new(SqliteClaimRepository::new(pool.clone()));
        let evidence_chains: Arc<dyn EvidenceChainRepository> =
            Arc::new(SqliteEvidenceChainRepository::new(pool.clone()));

        tracing::info!("Database initialized successfully");

        // Create HTTP client
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| veracity_core::CoreError::Storage(format!("HTTP client error: {e}")))?;

        // Load settings from disk
        let settings = <AppSettings as DesktopSettings>::load();

        let service = ServiceState {
            articles,
            subscriptions,
            topics,
            media,
            claims,
            evidence_chains,
            note_matcher: RwLock::new(NoteMatcher::new()),
            http_client,
            cn_api_url,
            settings: RwLock::new(settings),
        };

        Ok(Self {
            pool,
            service,
            ready: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Get the default database path.
    pub fn default_db_path() -> PathBuf {
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("veracity");
        data_dir.join("veracity.db")
    }
}

/// SQLite-backed implementation of `ReadStateStore` for the desktop app.
pub struct SqliteReadStateStore {
    pool: SqlitePool,
}

impl SqliteReadStateStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl veracity_service::read_state::ReadStateStore for SqliteReadStateStore {
    async fn mark_read(&self, article_id: &str) -> Result<bool, String> {
        sqlx::query(
            "INSERT OR REPLACE INTO read_articles (article_id, read_at) VALUES (?, datetime('now'))",
        )
        .bind(article_id)
        .execute(self.pool.pool())
        .await
        .map(|_| true)
        .map_err(|e| e.to_string())
    }

    async fn mark_unread(&self, article_id: &str) -> Result<bool, String> {
        sqlx::query("DELETE FROM read_articles WHERE article_id = ?")
            .bind(article_id)
            .execute(self.pool.pool())
            .await
            .map(|r| r.rows_affected() > 0)
            .map_err(|e| e.to_string())
    }

    async fn get_read_ids(&self, limit: usize) -> Result<Vec<String>, String> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT article_id FROM read_articles ORDER BY read_at DESC LIMIT ?",
        )
        .bind(limit as i64)
        .fetch_all(self.pool.pool())
        .await
        .map_err(|e| e.to_string())?;
        Ok(rows.into_iter().map(|(id,)| id).collect())
    }

    async fn clear_history(&self) -> Result<usize, String> {
        sqlx::query("DELETE FROM read_articles")
            .execute(self.pool.pool())
            .await
            .map(|r| r.rows_affected() as usize)
            .map_err(|e| e.to_string())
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

        assert!(db_path.exists());
        state.pool.close().await;
    }
}
