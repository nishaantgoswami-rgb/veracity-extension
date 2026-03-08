//! Ollama provider implementation.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, CONTENT_TYPE};
use serde::{Deserialize, Serialize};

use super::super::traits::{LlmProvider, ProviderError, ProviderResult};
use super::super::types::{
    ChatMessage, ChatResponse, InferenceTask, MessageRole, ModelCapability, ModelDescriptor,
    ModelProviderId, ProviderAuth, Usage,
};

/// Ollama provider implementation.
#[derive(Debug)]
pub struct OllamaProvider {
    endpoint: String,
    auth: ProviderAuth,
    http_client: reqwest::Client,
}

impl OllamaProvider {
    /// Create a new Ollama provider.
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

        for (key, value) in &self.auth.headers {
            if let Ok(key) = key.parse::<reqwest::header::HeaderName>() {
                if let Ok(value) = value.parse() {
                    headers.insert(key, value);
                }
            }
        }

        headers
    }

    async fn list_models(&self) -> ProviderResult<Vec<ModelDescriptor>> {
        let url = format!("{}/api/tags", self.endpoint.trim_end_matches('/'));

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
        struct TagsResponse {
            models: Vec<OllamaModel>,
        }

        #[derive(Deserialize)]
        struct OllamaModel {
            name: String,
            #[serde(default)]
            _model: Option<String>,
            #[serde(default)]
            size: Option<u64>,
            #[serde(default)]
            _digest: Option<String>,
            #[serde(default)]
            details: Option<ModelDetails>,
        }

        #[derive(Deserialize, Default)]
        struct ModelDetails {
            #[serde(default)]
            _format: Option<String>,
            #[serde(default)]
            family: Option<String>,
            #[serde(default)]
            _families: Option<Vec<String>>,
            #[serde(default)]
            _parameter_size: Option<String>,
            #[serde(default)]
            _quantization_level: Option<String>,
        }

        let response: TagsResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse models: {}", e)))?;

        let models = response
            .models
            .into_iter()
            .map(|m| {
                let family = m.details.as_ref().and_then(|d| d.family.clone());
                let mut capabilities = vec![ModelCapability::ChatCompletion];

                // Ollama models generally support these
                if let Some(ref fam) = family {
                    let fam_lower = fam.to_lowercase();
                    if fam_lower.contains("embed") {
                        capabilities.push(ModelCapability::Embeddings);
                    }
                }

                // Estimate context window based on model size (rough heuristic)
                let size = m.size.unwrap_or(0);
                let context_window = if size > 20_000_000_000 {
                    128000
                } else if size > 10_000_000_000 {
                    65536
                } else if size > 5_000_000_000 {
                    32768
                } else {
                    8192
                };

                ModelDescriptor {
                    id: m.name.clone(),
                    name: m.name,
                    provider: ModelProviderId::Ollama,
                    capabilities,
                    context_window,
                    supports_streaming: true,
                    supports_json_mode: true,
                    metadata: std::collections::HashMap::new(),
                }
            })
            .collect();

        Ok(models)
    }

    async fn chat(&self, task: InferenceTask) -> ProviderResult<ChatResponse> {
        let (prompt, system, model) = match task {
            InferenceTask::Chat {
                messages,
                temperature: _,
                max_tokens: _,
                model,
            } => {
                let system = messages
                    .iter()
                    .find(|m| m.role == MessageRole::System)
                    .map(|m| m.content.clone())
                    .unwrap_or_default();

                // Convert messages to Ollama format
                let mut prompt = String::new();
                for msg in messages.iter().filter(|m| m.role != MessageRole::System) {
                    let role = match msg.role {
                        MessageRole::User => "User",
                        MessageRole::Assistant => "Assistant",
                        _ => "User",
                    };
                    prompt.push_str(&format!("{}: {}\n", role, msg.content));
                }
                prompt.push_str("Assistant:");

                (prompt, system, model)
            }
            InferenceTask::StructuredExtraction {
                text,
                schema,
                system_prompt,
                model,
            } => {
                let schema_json = serde_json::to_string(&schema.schema).unwrap_or_default();
                let prompt = format!(
                    "{}\n\nExtract from the following text:\n{}\n\nOutput only valid JSON.",
                    system_prompt, text
                );
                (prompt, format!(
                    "You are a structured data extraction assistant. Output valid JSON matching this schema: {}",
                    schema_json
                ), model)
            }
            InferenceTask::Reasoning {
                prompt,
                include_cot,
                model,
            } => {
                let full_prompt = if include_cot {
                    format!(
                        "Think step by step about the following and provide your reasoning:\n{}",
                        prompt
                    )
                } else {
                    prompt
                };
                (full_prompt, String::new(), model)
            }
            InferenceTask::Summarization {
                text,
                max_length,
                model,
            } => {
                let prompt = format!(
                    "Summarize the following text{}:\n{}",
                    max_length
                        .map(|l| format!(" in {} words", l))
                        .unwrap_or_default(),
                    text
                );
                (prompt, String::new(), model)
            }
            _ => {
                return Err(ProviderError::UnsupportedOperation(
                    "Task type not supported by Ollama".to_string(),
                ))
            }
        };

        let model_id = model.ok_or_else(|| {
            ProviderError::ProviderError("No model specified. Please select a model.".to_string())
        })?;

        let request = GenerateRequest {
            model: model_id,
            prompt,
            system: if system.is_empty() {
                None
            } else {
                Some(system)
            },
            stream: false,
            options: GenerateOptions {
                temperature: Some(0.7),
                top_p: None,
                top_k: None,
                num_predict: None,
                stop: None,
            },
        };

        let url = format!("{}/api/generate", self.endpoint.trim_end_matches('/'));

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
        struct GenerateResponse {
            response: String,
            #[serde(default)]
            _context: Option<Vec<u32>>,
            #[serde(default)]
            _total_duration: Option<u64>,
            #[serde(default)]
            _load_duration: Option<u64>,
            #[serde(default)]
            prompt_eval_count: Option<u32>,
            #[serde(default)]
            eval_count: Option<u32>,
        }

        let response: GenerateResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse response: {}", e)))?;

        let prompt_tokens = response.prompt_eval_count.unwrap_or(0);
        let completion_tokens = response.eval_count.unwrap_or(0);

        Ok(ChatResponse {
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: response.response,
                name: None,
            },
            usage: Some(Usage {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens + completion_tokens,
            }),
            finish_reason: Some("stop".to_string()),
        })
    }
}

#[derive(Serialize)]
struct GenerateRequest {
    model: String,
    prompt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    stream: bool,
    options: GenerateOptions,
}

#[derive(Serialize, Default)]
struct GenerateOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    top_k: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    num_predict: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop: Option<Vec<String>>,
}

#[async_trait]
impl LlmProvider for OllamaProvider {
    fn provider_id(&self) -> ModelProviderId {
        ModelProviderId::Ollama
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
