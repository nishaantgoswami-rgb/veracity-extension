//! Application state management for Veracity desktop.
//!
//! This module manages the shared state that persists across Tauri commands,
//! including the SQLite database connection pool and repositories.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use veracity_core::llm::types::{ModelProviderId, ProviderAuth};
use veracity_core::llm::{ProviderConfig, ProviderRegistry};
use veracity_core::storage::sqlite::{
    SqliteArticleRepository, SqliteMediaRepository, SqlitePool, SqliteSubscriptionRepository,
    SqliteTopicRepository,
};
use veracity_core::storage::{ArticleRepository, SubscriptionRepository};
use veracity_core::{CoreResult, NoteMatcher};

/// Default Community Notes API endpoint.
pub const DEFAULT_CN_API_URL: &str = "https://vcn.mahakalp.dev";

/// Settings file name.
const SETTINGS_FILE: &str = "settings.json";

/// LLM provider type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LlmProvider {
    /// Local Ollama instance
    #[default]
    Ollama,
    /// OpenAI
    OpenAI,
    /// Anthropic (Claude)
    Anthropic,
    /// Google Gemini
    Gemini,
    /// Mistral AI
    Mistral,
    /// Cohere
    Cohere,
    /// Groq
    Groq,
    /// Azure OpenAI
    AzureOpenAI,
    /// Together AI
    TogetherAI,
    /// Perplexity
    Perplexity,
    /// xAI (Grok)
    Xai,
    /// DeepSeek
    DeepSeek,
    /// Meta (Llama)
    Meta,
    /// Hugging Face
    HuggingFace,
    /// Fireworks AI
    FireworksAI,
    /// SiliconFlow
    SiliconFlow,
    /// LangBase
    LangBase,
    /// Cloudflare Workers AI
    CloudflareAI,
    /// z.ai (GLM / Zhipu AI)
    Zhipu,
    /// MiniMax
    MiniMax,
}

/// Application settings that can be modified at runtime.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    /// Search provider type: "veracity_cloud", "duckduckgo", or custom SearXNG URL
    #[serde(default = "default_search_provider")]
    pub search_provider: String,
    /// Custom SearXNG instance URL (used when search_provider is a URL)
    #[serde(default)]
    pub searxng_url: Option<String>,
    /// LLM provider type
    #[serde(default)]
    pub llm_provider: LlmProvider,
    /// LLM API endpoint URL
    #[serde(default = "default_llm_endpoint")]
    pub llm_endpoint: String,
    /// LLM API key (required for OpenAI-compatible providers)
    pub llm_api_key: Option<String>,
    /// Selected LLM model for analysis
    #[serde(default)]
    pub llm_model: String,
}

fn default_search_provider() -> String {
    "duckduckgo".to_string()
}

fn default_llm_endpoint() -> String {
    LlmProvider::default_endpoint(&LlmProvider::Ollama)
}

impl LlmProvider {
    /// Get the default endpoint for a provider.
    #[allow(dead_code)]
    pub fn default_endpoint(provider: &LlmProvider) -> String {
        match provider {
            LlmProvider::Ollama => "http://localhost:11434".to_string(),
            LlmProvider::OpenAI => "https://api.openai.com/v1".to_string(),
            LlmProvider::Anthropic => "https://api.anthropic.com/v1".to_string(),
            LlmProvider::Gemini => "https://generativelanguage.googleapis.com/v1".to_string(),
            LlmProvider::Mistral => "https://api.mistral.ai/v1".to_string(),
            LlmProvider::Cohere => "https://api.cohere.ai/v1".to_string(),
            LlmProvider::Groq => "https://api.groq.com/openai/v1".to_string(),
            LlmProvider::AzureOpenAI => "https://{your-resource}.openai.azure.com".to_string(),
            LlmProvider::TogetherAI => "https://api.together.ai/v1".to_string(),
            LlmProvider::Perplexity => "https://api.perplexity.ai".to_string(),
            LlmProvider::Xai => "https://api.x.ai/v1".to_string(),
            LlmProvider::DeepSeek => "https://api.deepseek.com/v1".to_string(),
            LlmProvider::Meta => "https://api.meta.com/v1".to_string(),
            LlmProvider::HuggingFace => "https://api-inference.huggingface.co/v1".to_string(),
            LlmProvider::FireworksAI => "https://api.fireworks.ai/v1".to_string(),
            LlmProvider::SiliconFlow => "https://api.siliconflow.cn/v1".to_string(),
            LlmProvider::LangBase => "https://api.langbase.com/v1".to_string(),
            LlmProvider::CloudflareAI => {
                "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run".to_string()
            }
            LlmProvider::Zhipu => "https://api.z.ai/api/paas/v4".to_string(),
            LlmProvider::MiniMax => "https://api.minimax.io/v1".to_string(),
        }
    }

    /// Check if a provider requires an API key.
    #[allow(dead_code)]
    pub fn requires_api_key(provider: &LlmProvider) -> bool {
        !matches!(provider, LlmProvider::Ollama)
    }

    /// Get display name for a provider.
    #[allow(dead_code)]
    pub fn display_name(provider: &LlmProvider) -> &'static str {
        match provider {
            LlmProvider::Ollama => "Ollama (Local)",
            LlmProvider::OpenAI => "OpenAI",
            LlmProvider::Anthropic => "Anthropic (Claude)",
            LlmProvider::Gemini => "Google Gemini",
            LlmProvider::Mistral => "Mistral AI",
            LlmProvider::Cohere => "Cohere",
            LlmProvider::Groq => "Groq",
            LlmProvider::AzureOpenAI => "Azure OpenAI",
            LlmProvider::TogetherAI => "Together AI",
            LlmProvider::Perplexity => "Perplexity",
            LlmProvider::Xai => "xAI (Grok)",
            LlmProvider::DeepSeek => "DeepSeek",
            LlmProvider::Meta => "Meta (Llama)",
            LlmProvider::HuggingFace => "Hugging Face",
            LlmProvider::FireworksAI => "Fireworks AI",
            LlmProvider::SiliconFlow => "SiliconFlow",
            LlmProvider::LangBase => "LangBase",
            LlmProvider::CloudflareAI => "Cloudflare Workers AI",
            LlmProvider::Zhipu => "z.ai (GLM)",
            LlmProvider::MiniMax => "MiniMax",
        }
    }

    /// Parse a provider from a string.
    #[allow(dead_code)]
    pub fn from_str(s: &str) -> Option<LlmProvider> {
        match s.to_lowercase().as_str() {
            "ollama" => Some(LlmProvider::Ollama),
            "openai" => Some(LlmProvider::OpenAI),
            "anthropic" => Some(LlmProvider::Anthropic),
            "gemini" => Some(LlmProvider::Gemini),
            "mistral" => Some(LlmProvider::Mistral),
            "cohere" => Some(LlmProvider::Cohere),
            "groq" => Some(LlmProvider::Groq),
            "azure_openai" | "azure" => Some(LlmProvider::AzureOpenAI),
            "together_ai" | "togetherai" | "together" => Some(LlmProvider::TogetherAI),
            "perplexity" => Some(LlmProvider::Perplexity),
            "xai" => Some(LlmProvider::Xai),
            "deepseek" => Some(LlmProvider::DeepSeek),
            "meta" => Some(LlmProvider::Meta),
            "huggingface" | "hugging_face" => Some(LlmProvider::HuggingFace),
            "fireworks_ai" | "fireworksai" | "fireworks" => Some(LlmProvider::FireworksAI),
            "siliconflow" | "silicon_flow" => Some(LlmProvider::SiliconFlow),
            "langbase" | "lang_base" => Some(LlmProvider::LangBase),
            "cloudflare_ai" | "cloudflareai" | "cloudflare" => Some(LlmProvider::CloudflareAI),
            "zhipu" => Some(LlmProvider::Zhipu),
            "minimax" => Some(LlmProvider::MiniMax),
            _ => None,
        }
    }

    /// Convert to core ModelProviderId.
    #[allow(dead_code)]
    pub fn to_core(&self) -> ModelProviderId {
        match self {
            LlmProvider::Ollama => ModelProviderId::Ollama,
            LlmProvider::OpenAI => ModelProviderId::OpenAI,
            LlmProvider::Anthropic => ModelProviderId::Anthropic,
            LlmProvider::Gemini => ModelProviderId::Gemini,
            LlmProvider::Mistral => ModelProviderId::Mistral,
            LlmProvider::Cohere => ModelProviderId::Cohere,
            LlmProvider::Groq => ModelProviderId::Groq,
            LlmProvider::AzureOpenAI => ModelProviderId::AzureOpenAI,
            LlmProvider::TogetherAI => ModelProviderId::TogetherAI,
            LlmProvider::Perplexity => ModelProviderId::Perplexity,
            LlmProvider::Xai => ModelProviderId::Xai,
            LlmProvider::DeepSeek => ModelProviderId::DeepSeek,
            LlmProvider::Meta => ModelProviderId::Meta,
            LlmProvider::HuggingFace => ModelProviderId::HuggingFace,
            LlmProvider::FireworksAI => ModelProviderId::FireworksAI,
            LlmProvider::SiliconFlow => ModelProviderId::SiliconFlow,
            LlmProvider::LangBase => ModelProviderId::LangBase,
            LlmProvider::CloudflareAI => ModelProviderId::CloudflareAI,
            LlmProvider::Zhipu => ModelProviderId::Zhipu,
            LlmProvider::MiniMax => ModelProviderId::MiniMax,
        }
    }
}

impl From<ModelProviderId> for LlmProvider {
    fn from(id: ModelProviderId) -> Self {
        match id {
            ModelProviderId::Ollama => LlmProvider::Ollama,
            ModelProviderId::OpenAI => LlmProvider::OpenAI,
            ModelProviderId::Anthropic => LlmProvider::Anthropic,
            ModelProviderId::Gemini => LlmProvider::Gemini,
            ModelProviderId::Mistral => LlmProvider::Mistral,
            ModelProviderId::Cohere => LlmProvider::Cohere,
            ModelProviderId::Groq => LlmProvider::Groq,
            ModelProviderId::AzureOpenAI => LlmProvider::AzureOpenAI,
            ModelProviderId::TogetherAI => LlmProvider::TogetherAI,
            ModelProviderId::Perplexity => LlmProvider::Perplexity,
            ModelProviderId::Xai => LlmProvider::Xai,
            ModelProviderId::DeepSeek => LlmProvider::DeepSeek,
            ModelProviderId::Meta => LlmProvider::Meta,
            ModelProviderId::HuggingFace => LlmProvider::HuggingFace,
            ModelProviderId::FireworksAI => LlmProvider::FireworksAI,
            ModelProviderId::SiliconFlow => LlmProvider::SiliconFlow,
            ModelProviderId::LangBase => LlmProvider::LangBase,
            ModelProviderId::CloudflareAI => LlmProvider::CloudflareAI,
            ModelProviderId::Zhipu => LlmProvider::Zhipu,
            ModelProviderId::MiniMax => LlmProvider::MiniMax,
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            search_provider: default_search_provider(),
            searxng_url: None,
            llm_provider: LlmProvider::Ollama,
            llm_endpoint: LlmProvider::default_endpoint(&LlmProvider::Ollama),
            llm_api_key: None,
            llm_model: String::new(), // Will be set from available models
        }
    }
}

impl AppSettings {
    /// Get the settings file path.
    pub fn settings_path() -> PathBuf {
        let data_dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("veracity");
        data_dir.join(SETTINGS_FILE)
    }

    /// Load settings from disk, or return defaults if not found.
    pub fn load() -> Self {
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
        Self::default()
    }

    /// Save settings to disk.
    pub fn save(&self) -> std::io::Result<()> {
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

    /// Convert settings to provider registry.
    #[allow(dead_code)]
    pub fn to_provider_registry(&self) -> ProviderRegistry {
        let provider_id = match self.llm_provider {
            LlmProvider::Ollama => ModelProviderId::Ollama,
            LlmProvider::OpenAI => ModelProviderId::OpenAI,
            LlmProvider::Anthropic => ModelProviderId::Anthropic,
            LlmProvider::Gemini => ModelProviderId::Gemini,
            LlmProvider::Mistral => ModelProviderId::Mistral,
            LlmProvider::Cohere => ModelProviderId::Cohere,
            LlmProvider::Groq => ModelProviderId::Groq,
            LlmProvider::AzureOpenAI => ModelProviderId::AzureOpenAI,
            LlmProvider::TogetherAI => ModelProviderId::TogetherAI,
            LlmProvider::Perplexity => ModelProviderId::Perplexity,
            LlmProvider::Xai => ModelProviderId::Xai,
            LlmProvider::DeepSeek => ModelProviderId::DeepSeek,
            LlmProvider::Meta => ModelProviderId::Meta,
            LlmProvider::HuggingFace => ModelProviderId::HuggingFace,
            LlmProvider::FireworksAI => ModelProviderId::FireworksAI,
            LlmProvider::SiliconFlow => ModelProviderId::SiliconFlow,
            LlmProvider::LangBase => ModelProviderId::LangBase,
            LlmProvider::CloudflareAI => ModelProviderId::CloudflareAI,
            LlmProvider::Zhipu => ModelProviderId::Zhipu,
            LlmProvider::MiniMax => ModelProviderId::MiniMax,
        };

        let auth = if let Some(ref api_key) = self.llm_api_key {
            ProviderAuth::with_api_key(api_key.clone())
        } else {
            ProviderAuth::for_ollama()
        };

        let config = ProviderConfig {
            provider_id,
            endpoint: Some(self.llm_endpoint.clone()),
            auth,
        };

        ProviderRegistry::from_single(config)
    }
}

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
    /// Topic repository
    pub topics: SqliteTopicRepository,
    /// Media artifact repository
    pub media: SqliteMediaRepository,
    /// Community Notes matcher (fallback for offline mode)
    pub note_matcher: RwLock<NoteMatcher>,
    /// HTTP client for API requests
    pub http_client: reqwest::Client,
    /// Community Notes API URL
    pub cn_api_url: String,
    /// Runtime settings (SearXNG URL, etc.)
    pub settings: RwLock<AppSettings>,
    /// Ready flag for startup race condition protection
    pub ready: Arc<AtomicBool>,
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
    ///
    /// Creates the database file if it doesn't exist and runs migrations.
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

        // Connect to database (creates if missing, runs schema)
        let pool = SqlitePool::connect(&db_path).await?;

        // Create repositories
        let subscriptions: Arc<dyn SubscriptionRepository> =
            Arc::new(SqliteSubscriptionRepository::new(pool.clone()));
        let articles: Arc<dyn ArticleRepository> =
            Arc::new(SqliteArticleRepository::new(pool.clone()));
        let topics = SqliteTopicRepository::new(pool.clone());
        let media = SqliteMediaRepository::new(pool.clone());

        tracing::info!("Database initialized successfully");

        // Initialize empty note matcher (fallback for offline mode)
        let note_matcher = RwLock::new(NoteMatcher::new());

        // Create HTTP client with reasonable timeouts
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .connect_timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| veracity_core::CoreError::Storage(format!("HTTP client error: {e}")))?;

        // Load settings from disk
        let settings = AppSettings::load();

        // Initialize ready flag (false initially, set to true after manage)
        let ready = Arc::new(AtomicBool::new(false));

        Ok(Self {
            pool,
            subscriptions,
            articles,
            topics,
            media,
            note_matcher,
            http_client,
            cn_api_url,
            settings: RwLock::new(settings),
            ready,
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
