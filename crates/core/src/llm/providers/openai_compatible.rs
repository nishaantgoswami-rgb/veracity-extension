//! OpenAI-compatible provider implementation.
//!
//! This provider works with OpenAI and any API that implements the OpenAI-compatible
//! REST API format (e.g., Groq, TogetherAI, DeepSeek, Ollama with OpenAI compatibility, etc.).

use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};
use serde::{Deserialize, Serialize};

use super::super::traits::{LlmProvider, ProviderError, ProviderResult};
use super::super::types::{
    ChatMessage, ChatResponse, InferenceTask, MessageRole, ModelCapability, ModelDescriptor,
    ModelProviderId, ProviderAuth, Usage,
};

/// OpenAI-compatible provider.
#[derive(Debug)]
pub struct OpenAiCompatibleProvider {
    provider_id: ModelProviderId,
    endpoint: String,
    auth: ProviderAuth,
    http_client: reqwest::Client,
}

impl OpenAiCompatibleProvider {
    /// Create a new OpenAI-compatible provider.
    pub fn new(provider_id: ModelProviderId, endpoint: String, auth: ProviderAuth) -> Self {
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            provider_id,
            endpoint,
            auth,
            http_client,
        }
    }

    fn build_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, "application/json".parse().unwrap());

        if let Some(ref api_key) = self.auth.api_key {
            let auth_value = format!("Bearer {}", api_key);
            if let Ok(value) = auth_value.parse::<HeaderValue>() {
                headers.insert(AUTHORIZATION, value);
            }
        }

        // Add custom headers from auth
        for (key, value) in &self.auth.headers {
            if let Ok(key) = key.parse::<reqwest::header::HeaderName>() {
                if let Ok(value) = value.parse::<HeaderValue>() {
                    headers.insert(key, value);
                }
            }
        }

        headers
    }

    async fn list_models(&self) -> ProviderResult<Vec<ModelDescriptor>> {
        // MiniMax doesn't support /v1/models endpoint - return popular models
        if self.provider_id == ModelProviderId::MiniMax {
            use std::collections::HashMap;
            return Ok(vec![
                ModelDescriptor {
                    id: "abab6.5s-chat".to_string(),
                    name: "ABAB 6.5S Chat".to_string(),
                    provider: ModelProviderId::MiniMax,
                    capabilities: vec![ModelCapability::ChatCompletion],
                    context_window: 245760,
                    supports_streaming: true,
                    supports_json_mode: true,
                    metadata: HashMap::new(),
                },
                ModelDescriptor {
                    id: "abab6.5g-chat".to_string(),
                    name: "ABAB 6.5G Chat".to_string(),
                    provider: ModelProviderId::MiniMax,
                    capabilities: vec![ModelCapability::ChatCompletion],
                    context_window: 245760,
                    supports_streaming: true,
                    supports_json_mode: true,
                    metadata: HashMap::new(),
                },
                ModelDescriptor {
                    id: "abab6-chat".to_string(),
                    name: "ABAB 6 Chat".to_string(),
                    provider: ModelProviderId::MiniMax,
                    capabilities: vec![ModelCapability::ChatCompletion],
                    context_window: 8192,
                    supports_streaming: true,
                    supports_json_mode: false,
                    metadata: HashMap::new(),
                },
            ]);
        }

        let url = format!("{}/v1/models", self.endpoint.trim_end_matches('/'));

        let response = self
            .http_client
            .get(&url)
            .headers(self.build_headers())
            .send()
            .await
            .map_err(ProviderError::NetworkError)?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(ProviderError::ProviderError(format!(
                "Status {}: {}",
                status, body
            )));
        }

        #[derive(Deserialize)]
        struct ModelsResponse {
            data: Vec<ModelData>,
        }

        #[derive(Deserialize)]
        struct ModelData {
            id: String,
            #[serde(default)]
            name: Option<String>,
            #[serde(default)]
            context_window: Option<u32>,
            #[serde(default)]
            capabilities: Option<Vec<String>>,
        }

        let response: ModelsResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse models: {}", e)))?;

        let models = response
            .data
            .into_iter()
            .map(|m| {
                let capabilities = Self::infer_capabilities(&m.id, m.capabilities);
                ModelDescriptor {
                    id: m.id.clone(),
                    name: m.name.unwrap_or_else(|| m.id.clone()),
                    provider: self.provider_id,
                    capabilities,
                    context_window: m.context_window.unwrap_or(4096),
                    supports_streaming: true,
                    supports_json_mode: true,
                    metadata: std::collections::HashMap::new(),
                }
            })
            .collect();

        Ok(models)
    }

    fn infer_capabilities(model_id: &str, explicit: Option<Vec<String>>) -> Vec<ModelCapability> {
        if let Some(caps) = explicit {
            return caps
                .iter()
                .filter_map(|c| match c.as_str() {
                    "chat_completion" => Some(ModelCapability::ChatCompletion),
                    "structured_extraction" => Some(ModelCapability::StructuredExtraction),
                    "reasoning" => Some(ModelCapability::Reasoning),
                    "summarization" => Some(ModelCapability::Summarization),
                    "embeddings" => Some(ModelCapability::Embeddings),
                    "reranking" => Some(ModelCapability::Reranking),
                    "vision" => Some(ModelCapability::Vision),
                    "function_calling" => Some(ModelCapability::FunctionCalling),
                    _ => None,
                })
                .collect();
        }

        // Infer from model name
        let model_lower = model_id.to_lowercase();
        let mut caps = vec![ModelCapability::ChatCompletion];

        if model_lower.contains("embedding") || model_lower.contains("embed") {
            caps.push(ModelCapability::Embeddings);
        }
        if model_lower.contains("rerank") {
            caps.push(ModelCapability::Reranking);
        }
        if model_lower.contains("vision") || model_lower.contains("vision") {
            caps.push(ModelCapability::Vision);
        }

        caps
    }

    async fn chat(&self, task: InferenceTask) -> ProviderResult<ChatResponse> {
        let (messages, temperature, max_tokens, model) = match task {
            InferenceTask::Chat {
                messages,
                temperature,
                max_tokens,
                model,
            } => (messages, temperature, max_tokens, model),
            InferenceTask::StructuredExtraction {
                text,
                schema,
                system_prompt,
                model,
            } => {
                let schema_json = serde_json::to_string(&schema.schema).unwrap_or_default();
                let prompt = format!(
                    "{}\n\nExtract from the following text:\n{}",
                    system_prompt, text
                );
                (
                    vec![
                        ChatMessage {
                            role: MessageRole::System,
                            content: format!(
                                "You are a structured data extraction assistant. Output valid JSON matching this schema: {}",
                                schema_json
                            ),
                            name: None,
                        },
                        ChatMessage {
                            role: MessageRole::User,
                            content: prompt,
                            name: None,
                        },
                    ],
                    Some(0.0),
                    None,
                    model,
                )
            }
            InferenceTask::Reasoning {
                prompt,
                include_cot,
                model,
            } => {
                let content = if include_cot {
                    format!(
                        "Think step by step about the following and provide your reasoning:\n{}",
                        prompt
                    )
                } else {
                    prompt
                };
                (
                    vec![ChatMessage {
                        role: MessageRole::User,
                        content,
                        name: None,
                    }],
                    Some(0.7),
                    None,
                    model,
                )
            }
            InferenceTask::Summarization {
                text,
                max_length,
                model,
            } => (
                vec![ChatMessage {
                    role: MessageRole::User,
                    content: format!(
                        "Summarize the following text{}:\n{}",
                        max_length
                            .map(|l| format!(" in {} words", l))
                            .unwrap_or_default(),
                        text
                    ),
                    name: None,
                }],
                Some(0.5),
                None,
                model,
            ),
            _ => {
                return Err(ProviderError::UnsupportedOperation(
                    "Task type not supported by this provider".to_string(),
                ))
            }
        };

        let model_id = model.ok_or_else(|| {
            ProviderError::ProviderError("No model specified. Please select a model.".to_string())
        })?;

        let request = ChatRequest {
            model: model_id,
            messages: messages
                .into_iter()
                .map(|m| ChatRequestMessage {
                    role: match m.role {
                        MessageRole::System => "system".to_string(),
                        MessageRole::User => "user".to_string(),
                        MessageRole::Assistant => "assistant".to_string(),
                        MessageRole::Function => "function".to_string(),
                    },
                    content: m.content,
                    name: m.name,
                })
                .collect(),
            temperature,
            max_tokens,
            stream: false,
            response_format: None,
        };

        let url = format!(
            "{}/v1/chat/completions",
            self.endpoint.trim_end_matches('/')
        );

        let response = self
            .http_client
            .post(&url)
            .headers(self.build_headers())
            .json(&request)
            .send()
            .await
            .map_err(ProviderError::NetworkError)?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(ProviderError::ProviderError(format!(
                "Status {}: {}",
                status, body
            )));
        }

        #[derive(Deserialize)]
        struct ChatResponseBody {
            choices: Vec<Choice>,
            usage: Option<Usage>,
        }

        #[derive(Deserialize)]
        struct Choice {
            message: ResponseMessage,
        }

        #[derive(Deserialize)]
        struct ResponseMessage {
            role: String,
            content: String,
        }

        let response: ChatResponseBody = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse response: {}", e)))?;

        let choice =
            response.choices.into_iter().next().ok_or_else(|| {
                ProviderError::ProviderError("No response from model".to_string())
            })?;

        Ok(ChatResponse {
            message: ChatMessage {
                role: match choice.message.role.as_str() {
                    "system" => MessageRole::System,
                    "assistant" => MessageRole::Assistant,
                    "function" => MessageRole::Function,
                    _ => MessageRole::User,
                },
                content: choice.message.content,
                name: None,
            },
            usage: response.usage,
            finish_reason: Some("stop".to_string()),
        })
    }
}

#[derive(Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatRequestMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_format: Option<ResponseFormat>,
}

#[derive(Serialize)]
struct ChatRequestMessage {
    role: String,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

#[derive(Serialize)]
struct ResponseFormat {
    #[serde(rename = "type")]
    format_type: String,
}

#[async_trait]
impl LlmProvider for OpenAiCompatibleProvider {
    fn provider_id(&self) -> ModelProviderId {
        self.provider_id
    }

    fn endpoint(&self) -> &str {
        &self.endpoint
    }

    fn auth(&self) -> &ProviderAuth {
        &self.auth
    }

    async fn list_models(&self) -> ProviderResult<Vec<ModelDescriptor>> {
        self.list_models().await
    }

    async fn chat(&self, task: InferenceTask) -> ProviderResult<ChatResponse> {
        self.chat(task).await
    }
}
