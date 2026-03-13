//! Service state shared across all service operations.
//!
//! Uses trait objects for repositories so both SQLite (desktop) and
//! PostgreSQL (web) can be injected.

use std::sync::Arc;
use tokio::sync::RwLock;

use veracity_core::llm::types::ModelProviderId;
use veracity_core::llm::{ProviderAuth, ProviderConfig, ProviderRegistry};
use veracity_core::storage::{
    ArticleRepository, ClaimRepository, EvidenceChainRepository, MediaRepository,
    MonitorRepository, ReadStateRepository, SubscriptionRepository, TopicRepository,
    WorkspaceRepository,
};
use veracity_core::NoteMatcher;

use serde::{Deserialize, Serialize};

/// Default Community Notes API endpoint.
pub const DEFAULT_CN_API_URL: &str = "https://notes.veracity.life";

/// LLM provider type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum LlmProvider {
    #[default]
    Ollama,
    OpenAI,
    Anthropic,
    Gemini,
    Mistral,
    Cohere,
    Groq,
    AzureOpenAI,
    TogetherAI,
    Perplexity,
    Xai,
    DeepSeek,
    Meta,
    HuggingFace,
    FireworksAI,
    SiliconFlow,
    LangBase,
    CloudflareAI,
    Zhipu,
    MiniMax,
}

impl LlmProvider {
    /// Get the default endpoint for a provider.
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
    pub fn requires_api_key(provider: &LlmProvider) -> bool {
        !matches!(provider, LlmProvider::Ollama)
    }

    /// Parse a provider from a string.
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

/// Application settings that can be modified at runtime.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_search_provider")]
    pub search_provider: String,
    #[serde(default = "default_searxng_url")]
    pub searxng_url: Option<String>,
    #[serde(default)]
    pub llm_provider: LlmProvider,
    #[serde(default = "default_llm_endpoint")]
    pub llm_endpoint: String,
    pub llm_api_key: Option<String>,
    #[serde(default)]
    pub llm_model: String,
}

fn default_search_provider() -> String {
    "searxng".to_string()
}

fn default_searxng_url() -> Option<String> {
    Some("http://localhost:8888".to_string())
}

fn default_llm_endpoint() -> String {
    LlmProvider::default_endpoint(&LlmProvider::Ollama)
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            search_provider: default_search_provider(),
            searxng_url: default_searxng_url(),
            llm_provider: LlmProvider::Ollama,
            llm_endpoint: LlmProvider::default_endpoint(&LlmProvider::Ollama),
            llm_api_key: None,
            llm_model: String::new(),
        }
    }
}

impl AppSettings {
    /// Convert settings to a provider registry for LLM operations.
    pub fn to_provider_registry(&self) -> ProviderRegistry {
        let provider_id = self.llm_provider.to_core();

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

/// Shared service state used by all service functions.
///
/// All repository fields use trait objects so that SQLite (desktop)
/// or PostgreSQL (web) adapters can be injected at construction time.
pub struct ServiceState {
    pub articles: Arc<dyn ArticleRepository>,
    pub subscriptions: Arc<dyn SubscriptionRepository>,
    pub topics: Arc<dyn TopicRepository>,
    pub media: Arc<dyn MediaRepository>,
    pub claims: Arc<dyn ClaimRepository>,
    pub evidence_chains: Arc<dyn EvidenceChainRepository>,
    pub workspaces: Arc<dyn WorkspaceRepository>,
    pub read_state: Arc<dyn ReadStateRepository>,
    pub monitor: Arc<dyn MonitorRepository>,
    pub note_matcher: RwLock<NoteMatcher>,
    pub http_client: reqwest::Client,
    pub cn_api_url: String,
    pub settings: RwLock<AppSettings>,
}
