//! Provider registry for managing and discovering LLM providers.

use std::collections::HashMap;
use std::sync::Arc;

use super::providers::anthropic::AnthropicProvider;
use super::providers::gemini::GeminiProvider;
use super::providers::ollama::OllamaProvider;
use super::providers::openai_compatible::OpenAiCompatibleProvider;
use super::traits::{LlmProvider, ProviderError, ProviderResult};
use super::types::{
    ConnectionTestResult, ModelCapability, ModelDescriptor, ModelProviderId, ProviderAuth,
};

/// Registry for managing available LLM providers.
///
/// The registry maintains a list of all available providers and allows
/// filtering by capability and provider ID.
pub struct ProviderRegistry {
    providers: Arc<HashMap<ModelProviderId, Arc<dyn LlmProvider>>>,
}

impl ProviderRegistry {
    /// Create a new registry with the given provider configurations.
    pub fn new(configs: Vec<ProviderConfig>) -> Self {
        let mut providers = HashMap::new();

        for config in configs {
            let endpoint = config
                .endpoint
                .unwrap_or_else(|| config.provider_id.default_endpoint().to_string());

            let provider = match config.provider_id {
                ModelProviderId::Ollama => {
                    Arc::new(OllamaProvider::new(endpoint, config.auth)) as Arc<dyn LlmProvider>
                }
                ModelProviderId::OpenAI
                | ModelProviderId::Groq
                | ModelProviderId::TogetherAI
                | ModelProviderId::Mistral
                | ModelProviderId::Cohere
                | ModelProviderId::Perplexity
                | ModelProviderId::Xai
                | ModelProviderId::DeepSeek
                | ModelProviderId::Meta
                | ModelProviderId::HuggingFace
                | ModelProviderId::FireworksAI
                | ModelProviderId::SiliconFlow
                | ModelProviderId::LangBase
                | ModelProviderId::Zhipu
                | ModelProviderId::MiniMax
                | ModelProviderId::AzureOpenAI => Arc::new(OpenAiCompatibleProvider::new(
                    config.provider_id,
                    endpoint,
                    config.auth,
                )) as Arc<dyn LlmProvider>,
                ModelProviderId::Anthropic => {
                    Arc::new(AnthropicProvider::new(endpoint, config.auth)) as Arc<dyn LlmProvider>
                }
                ModelProviderId::Gemini => {
                    Arc::new(GeminiProvider::new(endpoint, config.auth)) as Arc<dyn LlmProvider>
                }
                ModelProviderId::CloudflareAI => Arc::new(OpenAiCompatibleProvider::new(
                    config.provider_id,
                    endpoint,
                    config.auth,
                )) as Arc<dyn LlmProvider>,
            };

            providers.insert(config.provider_id, provider);
        }

        Self {
            providers: Arc::new(providers),
        }
    }

    /// Create a registry from a single provider configuration.
    pub fn from_single(config: ProviderConfig) -> Self {
        Self::new(vec![config])
    }

    /// Get a provider by ID.
    pub fn get_provider(&self, provider_id: ModelProviderId) -> Option<Arc<dyn LlmProvider>> {
        self.providers.get(&provider_id).cloned()
    }

    /// Get all providers.
    pub fn get_all_providers(&self) -> Vec<Arc<dyn LlmProvider>> {
        self.providers.values().cloned().collect()
    }

    /// List all available models across all providers.
    pub async fn list_all_models(&self) -> Vec<ModelDescriptor> {
        let mut all_models = Vec::new();

        for provider in self.providers.values() {
            match provider.list_models().await {
                Ok(models) => all_models.extend(models),
                Err(e) => {
                    tracing::warn!(
                        provider = ?provider.provider_id(),
                        error = %e,
                        "Failed to list models for provider"
                    );
                }
            }
        }

        all_models
    }

    /// Filter models by capability.
    pub fn filter_by_capability(&self, _capability: ModelCapability) -> Vec<ModelDescriptor> {
        Vec::new()
    }

    /// Test connection to a specific provider.
    pub async fn test_provider(
        &self,
        provider_id: ModelProviderId,
    ) -> ProviderResult<ConnectionTestResult> {
        let provider = self.providers.get(&provider_id).ok_or_else(|| {
            ProviderError::NotAvailable(format!("Provider {:?} not configured", provider_id))
        })?;

        provider.test_connection().await
    }

    /// Test connection to all configured providers.
    pub async fn test_all_providers(&self) -> HashMap<ModelProviderId, ConnectionTestResult> {
        let mut results = HashMap::new();

        for (id, provider) in self.providers.iter() {
            let result = provider.test_connection().await;
            results.insert(
                *id,
                result.unwrap_or_else(|e| ConnectionTestResult {
                    success: false,
                    models: vec![],
                    error: Some(e.to_string()),
                    latency_ms: 0,
                }),
            );
        }

        results
    }

    /// Check if a provider is configured.
    pub fn has_provider(&self, provider_id: ModelProviderId) -> bool {
        self.providers.contains_key(&provider_id)
    }

    /// Get the number of configured providers.
    pub fn len(&self) -> usize {
        self.providers.len()
    }

    /// Check if the registry has no providers.
    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }
}

/// Configuration for a single provider.
#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub provider_id: ModelProviderId,
    pub endpoint: Option<String>,
    pub auth: ProviderAuth,
}

impl ProviderConfig {
    pub fn new(provider_id: ModelProviderId, auth: ProviderAuth) -> Self {
        Self {
            provider_id,
            endpoint: None,
            auth,
        }
    }

    pub fn with_endpoint(mut self, endpoint: impl Into<String>) -> Self {
        self.endpoint = Some(endpoint.into());
        self
    }

    pub fn build(self) -> Arc<dyn LlmProvider> {
        let endpoint = self
            .endpoint
            .unwrap_or_else(|| self.provider_id.default_endpoint().to_string());

        match self.provider_id {
            ModelProviderId::Ollama => Arc::new(OllamaProvider::new(endpoint, self.auth)),
            ModelProviderId::Anthropic => Arc::new(AnthropicProvider::new(endpoint, self.auth)),
            ModelProviderId::Gemini => Arc::new(GeminiProvider::new(endpoint, self.auth)),
            _ => Arc::new(OpenAiCompatibleProvider::new(
                self.provider_id,
                endpoint,
                self.auth,
            )),
        }
    }
}

/// Builder for creating a ProviderRegistry.
#[derive(Debug, Default)]
pub struct ProviderRegistryBuilder {
    configs: Vec<ProviderConfig>,
}

impl ProviderRegistryBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_provider(mut self, config: ProviderConfig) -> Self {
        self.configs.push(config);
        self
    }

    pub fn with_ollama(mut self, endpoint: Option<String>) -> Self {
        let endpoint =
            endpoint.unwrap_or_else(|| ModelProviderId::Ollama.default_endpoint().to_string());
        self.configs.push(ProviderConfig {
            provider_id: ModelProviderId::Ollama,
            endpoint: Some(endpoint),
            auth: ProviderAuth::for_ollama(),
        });
        self
    }

    pub fn with_openai(self, api_key: String, endpoint: Option<String>) -> Self {
        self.add_provider(ProviderConfig {
            provider_id: ModelProviderId::OpenAI,
            endpoint,
            auth: ProviderAuth::with_api_key(api_key),
        })
    }

    pub fn with_anthropic(self, api_key: String, endpoint: Option<String>) -> Self {
        self.add_provider(ProviderConfig {
            provider_id: ModelProviderId::Anthropic,
            endpoint,
            auth: ProviderAuth::with_api_key(api_key),
        })
    }

    pub fn with_gemini(self, api_key: String, endpoint: Option<String>) -> Self {
        self.add_provider(ProviderConfig {
            provider_id: ModelProviderId::Gemini,
            endpoint,
            auth: ProviderAuth::with_api_key(api_key),
        })
    }

    pub fn with_openai_compatible(
        self,
        provider_id: ModelProviderId,
        api_key: String,
        endpoint: Option<String>,
    ) -> Self {
        self.add_provider(ProviderConfig {
            provider_id,
            endpoint,
            auth: ProviderAuth::with_api_key(api_key),
        })
    }

    pub fn build(self) -> ProviderRegistry {
        ProviderRegistry::new(self.configs)
    }
}
