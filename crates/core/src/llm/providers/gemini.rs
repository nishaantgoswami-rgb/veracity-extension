//! Google Gemini provider implementation.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::header::{HeaderMap, HeaderValue, CONTENT_TYPE};
use serde::{Deserialize, Serialize};

use super::super::traits::{LlmProvider, ProviderError, ProviderResult};
use super::super::types::{
    ChatMessage, ChatResponse, InferenceTask, MessageRole, ModelCapability, ModelDescriptor,
    ModelProviderId, ProviderAuth, Usage,
};

/// Gemini provider implementation.
#[derive(Debug)]
pub struct GeminiProvider {
    endpoint: String,
    auth: ProviderAuth,
    http_client: reqwest::Client,
}

impl GeminiProvider {
    /// Create a new Gemini provider.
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

    fn get_api_key(&self) -> Option<String> {
        self.auth.api_key.clone()
    }

    fn build_url(&self, path: &str) -> String {
        let api_key = self.get_api_key().unwrap_or_default();
        format!(
            "{}{}?key={}",
            self.endpoint.trim_end_matches('/'),
            path,
            api_key
        )
    }

    fn build_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, "application/json".parse().unwrap());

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
        let url = self.build_url("/models");

        tracing::debug!("Gemini list_models: GET {}", url);

        let response = self
            .http_client
            .get(&url)
            .headers(self.build_headers())
            .send()
            .await
            .map_err(|e| {
                tracing::error!("Gemini HTTP error: {}", e);
                ProviderError::NetworkError(e)
            })?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            tracing::error!(
                "Gemini list_models failed: status={}, body={}",
                status,
                body
            );
            return Err(ProviderError::ProviderError(format!(
                "Status {}: {}",
                status, body
            )));
        }

        #[derive(Deserialize)]
        struct ModelsResponse {
            models: Vec<GeminiModel>,
        }

        #[derive(Deserialize)]
        struct GeminiModel {
            name: String,
            #[serde(default)]
            display_name: Option<String>,
            #[serde(default)]
            _description: Option<String>,
            #[serde(default)]
            input_token_limit: Option<u32>,
            #[serde(default)]
            _output_token_limit: Option<u32>,
            #[serde(default)]
            supported_generation_methods: Option<Vec<String>>,
        }

        let response: ModelsResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse models: {}", e)))?;

        tracing::debug!(
            "Gemini raw response: {} models found",
            response.models.len()
        );

        let models: Vec<ModelDescriptor> = response
            .models
            .into_iter()
            .filter_map(|m| {
                let name = m.name.rsplit('/').next()?.to_string();
                let display_name = m.display_name.unwrap_or_else(|| name.clone());

                // Filter to generation models only
                let supported_methods = m.supported_generation_methods.unwrap_or_default();
                tracing::debug!("Model {} supported_methods: {:?}", name, supported_methods);

                // Be more lenient - accept models with any generation capability
                let has_generation = supported_methods.iter().any(|s| {
                    s.contains("generate")
                        || s.contains("predict")
                        || s.contains("chat")
                        || s.contains("completion")
                });

                // If it's a known text model but doesn't have generation methods listed, include it anyway
                let is_known_text_model =
                    name.contains("gemini") || name.contains("text") || name.contains("chat");

                if !has_generation && !supported_methods.is_empty() && !is_known_text_model {
                    // If methods exist but none look like generation, and it's not a known text model, skip
                    return None;
                }

                let mut capabilities = vec![ModelCapability::ChatCompletion];

                if supported_methods.iter().any(|s| s.contains("countTokens")) {
                    capabilities.push(ModelCapability::StructuredExtraction);
                }

                Some(ModelDescriptor {
                    id: name,
                    name: display_name,
                    provider: ModelProviderId::Gemini,
                    capabilities,
                    context_window: m.input_token_limit.unwrap_or(32768),
                    supports_streaming: true,
                    supports_json_mode: true,
                    metadata: std::collections::HashMap::new(),
                })
            })
            .collect();

        tracing::debug!("Gemini returning {} models after filtering", models.len());
        Ok(models)
    }

    async fn chat(&self, task: InferenceTask) -> ProviderResult<ChatResponse> {
        let (contents, system_instruction, temperature, max_tokens, model) = match task {
            InferenceTask::Chat {
                messages,
                temperature,
                max_tokens,
                model,
            } => {
                let system_instruction = messages
                    .iter()
                    .find(|m| m.role == MessageRole::System)
                    .map(|m| m.content.clone())
                    .unwrap_or_default();

                let user_contents: Vec<_> = messages
                    .into_iter()
                    .filter(|m| m.role != MessageRole::System)
                    .map(|m| Content {
                        role: match m.role {
                            MessageRole::User => "user".to_string(),
                            MessageRole::Assistant => "model".to_string(),
                            _ => "user".to_string(),
                        },
                        parts: vec![Part {
                            text: Some(m.content),
                        }],
                    })
                    .collect();

                (
                    user_contents,
                    system_instruction,
                    temperature,
                    max_tokens,
                    model,
                )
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
                    vec![Content {
                        role: "user".to_string(),
                        parts: vec![Part {
                            text: Some(prompt),
                        }],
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
                    vec![Content {
                        role: "user".to_string(),
                        parts: vec![Part {
                            text: Some(content),
                        }],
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
                vec![Content {
                    role: "user".to_string(),
                    parts: vec![Part {
                        text: Some(format!(
                            "Summarize the following text{}:\n{}",
                            max_length
                                .map(|l| format!(" in {} words", l))
                                .unwrap_or_default(),
                            text
                        )),
                    }],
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

        let generation_config = GenerationConfig {
            temperature,
            max_output_tokens: max_tokens,
            response_mime_type: Some("text/plain".to_string()),
        };

        let request = GenerateContentRequest {
            contents,
            system_instruction: if system_instruction.is_empty() {
                None
            } else {
                Some(Content {
                    role: "system".to_string(),
                    parts: vec![Part {
                        text: Some(system_instruction),
                    }],
                })
            },
            generation_config,
        };

        let model_id = model.ok_or_else(|| {
            ProviderError::ProviderError("No model specified. Please select a model.".to_string())
        })?;
        let url = self.build_url(&format!("/models/{}:generateContent", model_id));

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
            candidates: Option<Vec<Candidate>>,
            #[serde(default)]
            usage_metadata: Option<UsageMetadata>,
        }

        #[derive(Deserialize)]
        struct Candidate {
            content: Content,
        }

        #[derive(Deserialize)]
        struct UsageMetadata {
            #[serde(rename = "promptTokenCount")]
            prompt_token_count: Option<u32>,
            #[serde(rename = "candidatesTokenCount")]
            candidates_token_count: Option<u32>,
            #[serde(rename = "totalTokenCount")]
            total_token_count: Option<u32>,
        }

        let response: GenerateResponse = response
            .json()
            .await
            .map_err(|e| ProviderError::ParseError(format!("Failed to parse response: {}", e)))?;

        let candidate = response
            .candidates
            .and_then(|c| c.into_iter().next())
            .ok_or_else(|| ProviderError::ProviderError("No response from model".to_string()))?;

        let text = candidate
            .content
            .parts
            .into_iter()
            .filter_map(|p| p.text)
            .collect::<Vec<_>>()
            .join("\n");

        let usage = response.usage_metadata.map(|u| Usage {
            prompt_tokens: u.prompt_token_count.unwrap_or(0),
            completion_tokens: u.candidates_token_count.unwrap_or(0),
            total_tokens: u.total_token_count.unwrap_or(0),
        });

        Ok(ChatResponse {
            message: ChatMessage {
                role: MessageRole::Assistant,
                content: text,
                name: None,
            },
            usage,
            finish_reason: Some("STOP".to_string()),
        })
    }
}

#[derive(Serialize)]
struct GenerateContentRequest {
    contents: Vec<Content>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<Content>,
    generation_config: GenerationConfig,
}

#[derive(Serialize, Deserialize, Default)]
struct Content {
    role: String,
    parts: Vec<Part>,
}

#[derive(Serialize, Deserialize, Default)]
struct Part {
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct GenerationConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_mime_type: Option<String>,
}

#[async_trait]
impl LlmProvider for GeminiProvider {
    fn provider_id(&self) -> ModelProviderId {
        ModelProviderId::Gemini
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
