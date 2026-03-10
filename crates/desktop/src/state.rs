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
    SqliteMediaRepository, SqliteMonitorRepository, SqlitePool, SqliteReadStateRepository,
    SqliteSubscriptionRepository, SqliteTopicRepository, SqliteWorkspaceRepository,
};
use veracity_core::storage::{
    ArticleRepository, ClaimRepository, EvidenceChainRepository, MediaRepository,
    MonitorRepository, ReadStateRepository, SubscriptionRepository, TopicRepository,
    WorkspaceRepository,
};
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
    /// SQLite connection pool (desktop-specific)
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
        let workspaces: Arc<dyn WorkspaceRepository> =
            Arc::new(SqliteWorkspaceRepository::new(pool.clone()));
        let read_state: Arc<dyn ReadStateRepository> =
            Arc::new(SqliteReadStateRepository::new(pool.clone()));
        let monitor: Arc<dyn MonitorRepository> =
            Arc::new(SqliteMonitorRepository::new(pool.clone()));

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
            workspaces,
            read_state,
            monitor,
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
