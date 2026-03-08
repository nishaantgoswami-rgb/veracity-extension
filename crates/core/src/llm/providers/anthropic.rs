//! Anthropic (Claude) provider implementation.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use serde::{Deserialize, Serialize};

use super::super::traits::{LlmProvider, ProviderError, ProviderResult};
use super::super::types::{
    ChatMessage, ChatResponse, InferenceTask, MessageRole, ModelCapability, ModelDescriptor,
    ModelProviderId, ProviderAuth, Usage,
};

const ANTHROPIC_API_VERSION: &str = "2023-06-01";

/// Anthropic provider implementation.
#[derive(Debug)]
pub struct AnthropicProvider {
    endpoint: String,
    auth: ProviderAuth,
    http_client: reqwest::Client,
}

impl AnthropicProvider {
    /// Create a new Anthropic provider.
    pub fn new(endpoint: String, auth: ProviderAuth) -> Self {
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            endpoint,
            auth,
            http_client,
        }
    }

    fn build_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, "application/json".parse().unwrap());
        headers.insert("anthropic-version", ANTHROPIC_API_VERSION.parse().unwrap());

        if let Some(ref api_key) = self.auth.api_key {
            if let Ok(value) = api_key.parse::<HeaderValue>() {
                headers.insert("x-api-key", value);
            }
        }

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
            data: Vec<AnthropicModel>,
        }

        #[derive(Deserialize)]
        struct AnthropicModel {
            id: String,
            #[serde(default)]
            display_name: Option<String>,
            #[serde(default)]
            context_window: Option<u32>,
        }

        let response: ModelsResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse models: {}", e)))?;

        let models = response
            .data
            .into_iter()
            .map(|m| ModelDescriptor {
                id: m.id.clone(),
                name: m.display_name.unwrap_or_else(|| m.id.clone()),
                provider: ModelProviderId::Anthropic,
                capabilities: vec![
                    ModelCapability::ChatCompletion,
                    ModelCapability::StructuredExtraction,
                    ModelCapability::Reasoning,
                    ModelCapability::Vision,
                ],
                context_window: m.context_window.unwrap_or(200000),
                supports_streaming: true,
                supports_json_mode: true,
                metadata: std::collections::HashMap::new(),
            })
            .collect();

        Ok(models)
    }

    async fn chat(&self, task: InferenceTask) -> ProviderResult<ChatResponse> {
        let (messages, system, temperature, max_tokens, model) = match task {
            InferenceTask::Chat {
                messages,
                temperature,
                max_tokens,
                model,
            } => {
                let system = messages
                    .iter()
                    .find(|m| m.role == MessageRole::System)
                    .map(|m| m.content.clone())
                    .unwrap_or_default();
                let user_messages: Vec<_> = messages
                    .into_iter()
                    .filter(|m| m.role != MessageRole::System)
                    .collect();
                (user_messages, system, temperature, max_tokens, model)
            }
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
                    vec![ChatMessage {
                        role: MessageRole::User,
                        content: prompt,
                        name: None,
                    }],
                    format!(
                        "You are a structured data extraction assistant. Output valid JSON matching this schema: {}",
                        schema_json
                    ),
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
                    String::new(),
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
                String::new(),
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

        let request = AnthropicRequest {
            model: model_id,
            messages: messages
                .into_iter()
                .map(|m| AnthropicMessage {
                    role: match m.role {
                        MessageRole::User => "user".to_string(),
                        MessageRole::Assistant => "assistant".to_string(),
                        _ => "user".to_string(),
                    },
                    content: m.content,
                })
                .collect(),
            system: if system.is_empty() {
                None
            } else {
                Some(system)
            },
            temperature,
            max_tokens: max_tokens.unwrap_or(4096),
            stream: false,
        };

        let url = format!("{}/v1/messages", self.endpoint.trim_end_matches('/'));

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
        struct AnthropicResponse {
            content: Vec<ContentBlock>,
            usage: AnthropicUsage,
        }

        #[derive(Deserialize)]
        struct ContentBlock {
            #[serde(rename = "type")]
            block_type: String,
            text: Option<String>,
        }

        #[derive(Deserialize)]
        struct AnthropicUsage {
            #[serde(rename = "input_tokens")]
            input_tokens: u32,
            #[serde(rename = "output_tokens")]
            output_tokens: u32,
        }

        let response: AnthropicResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse response: {}", e)))?;

        let text = response
            .content
            .into_iter()
            .find(|c| c.block_type == "text")
            .and_then(|c| c.text)
            .unwrap_or_default();

        Ok(ChatResponse {
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: text,
                name: None,
            },
            usage: Some(Usage {
                prompt_tokens: response.usage.input_tokens,
                completion_tokens: response.usage.output_tokens,
                total_tokens: response.usage.input_tokens + response.usage.output_tokens,
            }),
            finish_reason: Some("end_turn".to_string()),
        })
    }
}

#[derive(Serialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<AnthropicMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    max_tokens: u32,
    stream: bool,
}

#[derive(Serialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

#[async_trait]
impl LlmProvider for AnthropicProvider {
    fn provider_id(&self) -> ModelProviderId {
        ModelProviderId::Anthropic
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
