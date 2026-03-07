//! Trait definitions for LLM providers.

use async_trait::async_trait;

use super::types::{
    ChatResponse, ConnectionTestResult, EmbeddingsResponse, InferenceTask, ModelDescriptor,
    ModelProviderId, ProviderAuth, RerankResponse, StructuredExtractionResponse,
};

/// Error type for LLM provider operations.
#[derive(thiserror::Error, Debug)]
pub enum ProviderError {
    #[error("Provider not available: {0}")]
    NotAvailable(String),

    #[error("Authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("Rate limited: {0}")]
    RateLimited(String),

    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("Invalid model: {0}")]
    InvalidModel(String),

    #[error("Provider error: {0}")]
    ProviderError(String),

    #[error("Network error: {0}")]
    NetworkError(#[from] reqwest::Error),

    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("Unsupported operation: {0}")]
    UnsupportedOperation(String),
}

/// Result type for provider operations.
pub type ProviderResult<T> = Result<T, ProviderError>;

/// Trait for LLM providers.
///
/// This trait defines the interface for interacting with different LLM providers.
/// Each provider implements this trait with its specific API details.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Get the provider identifier.
    fn provider_id(&self) -> ModelProviderId;

    /// Get the endpoint URL for this provider.
    fn endpoint(&self) -> &str;

    /// Get authentication info for this provider.
    fn auth(&self) -> &ProviderAuth;

    /// Test the connection to this provider.
    async fn test_connection(&self) -> ProviderResult<ConnectionTestResult> {
        let start = std::time::Instant::now();
        let models = self.list_models().await?;
        let latency_ms = start.elapsed().as_millis() as u64;

        Ok(ConnectionTestResult {
            success: true,
            models,
            error: None,
            latency_ms,
        })
    }

    /// List available models from this provider.
    async fn list_models(&self) -> ProviderResult<Vec<ModelDescriptor>>;

    /// Execute a chat completion request.
    async fn chat(&self, task: InferenceTask) -> ProviderResult<ChatResponse>;

    /// Execute a chat completion with structured output schema.
    async fn chat_with_schema(
        &self,
        messages: Vec<super::types::ChatMessage>,
        schema: super::types::StructuredOutputSchema,
        _temperature: Option<f32>,
        model: Option<String>,
    ) -> ProviderResult<StructuredExtractionResponse> {
        let task = InferenceTask::StructuredExtraction {
            text: messages
                .last()
                .map(|m| m.content.clone())
                .unwrap_or_default(),
            schema,
            system_prompt: messages
                .iter()
                .find(|m| m.role == super::types::MessageRole::System)
                .map(|m| m.content.clone())
                .unwrap_or_default(),
            model,
        };
        let response = self.chat(task).await?;

        let data = serde_json::from_str(&response.message.content)
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse JSON: {}", e)))?;

        Ok(StructuredExtractionResponse {
            data,
            raw_response: response.message.content,
        })
    }

    /// Get embeddings for texts.
    async fn embeddings(
        &self,
        texts: Vec<String>,
        model: Option<String>,
    ) -> ProviderResult<EmbeddingsResponse> {
        let task = InferenceTask::Embeddings {
            texts,
            model: model.clone(),
        };
        let response = self.chat(task).await?;

        let embeddings: Vec<Vec<f32>> = serde_json::from_str(&response.message.content)
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse embeddings: {}", e)))?;

        Ok(EmbeddingsResponse {
            embeddings,
            model: model.unwrap_or_default(),
            usage: response.usage,
        })
    }

    /// Rerank documents for a query.
    async fn rerank(
        &self,
        query: String,
        documents: Vec<String>,
        top_n: Option<u32>,
    ) -> ProviderResult<RerankResponse> {
        let task = InferenceTask::Rerank {
            query,
            documents,
            top_n,
        };
        let response = self.chat(task).await?;

        let results: Vec<super::types::RerankResult> =
            serde_json::from_str(&response.message.content).map_err(|e| {
                ProviderError::ParseError(format!("Failed to parse rerank results: {}", e))
            })?;

        Ok(RerankResponse { results })
    }
}
