//! Core types for the LLM provider abstraction layer.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use std::fmt;

/// Capabilities that an LLM model may support.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapability {
    /// Standard chat completion
    ChatCompletion,
    /// Structured extraction with JSON schema
    StructuredExtraction,
    /// Chain-of-thought / reasoning
    Reasoning,
    /// Text summarization
    Summarization,
    /// Text embeddings for similarity search
    Embeddings,
    /// Reranking search results
    Reranking,
    /// Image/vision understanding
    Vision,
    /// Function calling / tools
    FunctionCalling,
}

impl ModelCapability {
    /// Get all known capabilities.
    pub fn all() -> Vec<ModelCapability> {
        vec![
            ModelCapability::ChatCompletion,
            ModelCapability::StructuredExtraction,
            ModelCapability::Reasoning,
            ModelCapability::Summarization,
            ModelCapability::Embeddings,
            ModelCapability::Reranking,
            ModelCapability::Vision,
            ModelCapability::FunctionCalling,
        ]
    }
}

/// Identifier for an LLM provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelProviderId {
    /// Local Ollama instance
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
    /// Zhipu AI (GLM)
    Zhipu,
    /// MiniMax
    MiniMax,
}

impl ModelProviderId {
    /// Get the default endpoint for this provider.
    pub fn default_endpoint(&self) -> &'static str {
        match self {
            ModelProviderId::Ollama => "http://localhost:11434",
            ModelProviderId::OpenAI => "https://api.openai.com/v1",
            ModelProviderId::Anthropic => "https://api.anthropic.com",
            ModelProviderId::Gemini => "https://generativelanguage.googleapis.com/v1",
            ModelProviderId::Mistral => "https://api.mistral.ai/v1",
            ModelProviderId::Cohere => "https://api.cohere.ai/v1",
            ModelProviderId::Groq => "https://api.groq.com/openai/v1",
            ModelProviderId::AzureOpenAI => "https://{resource}.openai.azure.com",
            ModelProviderId::TogetherAI => "https://api.together.ai/v1",
            ModelProviderId::Perplexity => "https://api.perplexity.ai",
            ModelProviderId::Xai => "https://api.x.ai/v1",
            ModelProviderId::DeepSeek => "https://api.deepseek.com/v1",
            ModelProviderId::Meta => "https://api.meta.com/v1",
            ModelProviderId::HuggingFace => "https://api-inference.huggingface.co/v1",
            ModelProviderId::FireworksAI => "https://api.fireworks.ai/v1",
            ModelProviderId::SiliconFlow => "https://api.siliconflow.cn/v1",
            ModelProviderId::LangBase => "https://api.langbase.com/v1",
            ModelProviderId::CloudflareAI => {
                "https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run"
            }
            ModelProviderId::Zhipu => "https://api.z.ai/api/paas/v4",
            ModelProviderId::MiniMax => "https://api.minimax.io/v1",
        }
    }

    /// Check if this provider requires an API key.
    pub fn requires_api_key(&self) -> bool {
        !matches!(self, ModelProviderId::Ollama)
    }

    /// Get display name for this provider.
    pub fn display_name(&self) -> &'static str {
        match self {
            ModelProviderId::Ollama => "Ollama (Local)",
            ModelProviderId::OpenAI => "OpenAI",
            ModelProviderId::Anthropic => "Anthropic (Claude)",
            ModelProviderId::Gemini => "Google Gemini",
            ModelProviderId::Mistral => "Mistral AI",
            ModelProviderId::Cohere => "Cohere",
            ModelProviderId::Groq => "Groq",
            ModelProviderId::AzureOpenAI => "Azure OpenAI",
            ModelProviderId::TogetherAI => "Together AI",
            ModelProviderId::Perplexity => "Perplexity",
            ModelProviderId::Xai => "xAI (Grok)",
            ModelProviderId::DeepSeek => "DeepSeek",
            ModelProviderId::Meta => "Meta (Llama)",
            ModelProviderId::HuggingFace => "Hugging Face",
            ModelProviderId::FireworksAI => "Fireworks AI",
            ModelProviderId::SiliconFlow => "SiliconFlow",
            ModelProviderId::LangBase => "LangBase",
            ModelProviderId::CloudflareAI => "Cloudflare Workers AI",
            ModelProviderId::Zhipu => "z.ai (GLM)",
            ModelProviderId::MiniMax => "MiniMax",
        }
    }

    /// Check if this provider uses OpenAI-compatible API.
    pub fn is_openai_compatible(&self) -> bool {
        matches!(
            self,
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
                | ModelProviderId::AzureOpenAI
        )
    }
}

impl TryFrom<&str> for ModelProviderId {
    type Error = String;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value.to_lowercase().as_str() {
            "ollama" => Ok(ModelProviderId::Ollama),
            "openai" => Ok(ModelProviderId::OpenAI),
            "anthropic" => Ok(ModelProviderId::Anthropic),
            "gemini" => Ok(ModelProviderId::Gemini),
            "mistral" => Ok(ModelProviderId::Mistral),
            "cohere" => Ok(ModelProviderId::Cohere),
            "groq" => Ok(ModelProviderId::Groq),
            "azure_openai" | "azure" => Ok(ModelProviderId::AzureOpenAI),
            "together_ai" | "togetherai" | "together" => Ok(ModelProviderId::TogetherAI),
            "perplexity" => Ok(ModelProviderId::Perplexity),
            "xai" => Ok(ModelProviderId::Xai),
            "deepseek" => Ok(ModelProviderId::DeepSeek),
            "meta" => Ok(ModelProviderId::Meta),
            "huggingface" | "hugging_face" => Ok(ModelProviderId::HuggingFace),
            "fireworks_ai" | "fireworksai" | "fireworks" => Ok(ModelProviderId::FireworksAI),
            "siliconflow" | "silicon_flow" => Ok(ModelProviderId::SiliconFlow),
            "langbase" | "lang_base" => Ok(ModelProviderId::LangBase),
            "cloudflare_ai" | "cloudflareai" | "cloudflare" => Ok(ModelProviderId::CloudflareAI),
            "zhipu" => Ok(ModelProviderId::Zhipu),
            "minimax" => Ok(ModelProviderId::MiniMax),
            _ => Err(format!("Unknown provider: {}", value)),
        }
    }
}

impl fmt::Display for ModelProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            ModelProviderId::Ollama => "ollama",
            ModelProviderId::OpenAI => "openai",
            ModelProviderId::Anthropic => "anthropic",
            ModelProviderId::Gemini => "gemini",
            ModelProviderId::Mistral => "mistral",
            ModelProviderId::Cohere => "cohere",
            ModelProviderId::Groq => "groq",
            ModelProviderId::AzureOpenAI => "azure_openai",
            ModelProviderId::TogetherAI => "together_ai",
            ModelProviderId::Perplexity => "perplexity",
            ModelProviderId::Xai => "xai",
            ModelProviderId::DeepSeek => "deepseek",
            ModelProviderId::Meta => "meta",
            ModelProviderId::HuggingFace => "huggingface",
            ModelProviderId::FireworksAI => "fireworks_ai",
            ModelProviderId::SiliconFlow => "siliconflow",
            ModelProviderId::LangBase => "langbase",
            ModelProviderId::CloudflareAI => "cloudflare_ai",
            ModelProviderId::Zhipu => "zhipu",
            ModelProviderId::MiniMax => "minimax",
        };
        write!(f, "{}", s)
    }
}

/// Descriptor for an LLM model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelDescriptor {
    /// Unique identifier for the model (e.g., "gpt-4o", "claude-3-opus")
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Provider that hosts this model
    pub provider: ModelProviderId,
    /// Capabilities supported by this model
    pub capabilities: Vec<ModelCapability>,
    /// Maximum context window size in tokens
    pub context_window: u32,
    /// Whether the model supports streaming responses
    pub supports_streaming: bool,
    /// Whether the model supports JSON mode / structured output
    pub supports_json_mode: bool,
    /// Additional metadata about the model
    #[serde(default)]
    pub metadata: HashMap<String, String>,
}

impl ModelDescriptor {
    /// Check if this model supports a specific capability.
    pub fn supports(&self, capability: ModelCapability) -> bool {
        self.capabilities.contains(&capability)
    }
}

/// Type of inference task being requested.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InferenceTask {
    /// Standard chat completion
    Chat {
        /// Chat messages
        messages: Vec<ChatMessage>,
        /// Optional temperature setting
        temperature: Option<f32>,
        /// Optional max tokens
        max_tokens: Option<u32>,
        /// Model ID to use (e.g., "gpt-4o", "llama3.2:3b")
        model: Option<String>,
    },
    /// Structured extraction with JSON schema
    StructuredExtraction {
        /// Input text to extract from
        text: String,
        /// JSON schema for extraction
        schema: StructuredOutputSchema,
        /// System prompt for extraction
        system_prompt: String,
        /// Model ID to use
        model: Option<String>,
    },
    /// Reasoning task
    Reasoning {
        /// The problem or question
        prompt: String,
        /// Whether to include chain-of-thought
        include_cot: bool,
        /// Model ID to use
        model: Option<String>,
    },
    /// Summarization
    Summarization {
        /// Text to summarize
        text: String,
        /// Target summary length
        max_length: Option<u32>,
        /// Model ID to use
        model: Option<String>,
    },
    /// Embeddings
    Embeddings {
        /// Texts to embed
        texts: Vec<String>,
        /// Embedding model to use
        model: Option<String>,
    },
    /// Reranking
    Rerank {
        /// Query string
        query: String,
        /// List of documents to rerank
        documents: Vec<String>,
        /// Number of results to return
        top_n: Option<u32>,
    },
}

/// A chat message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    /// Role of the message sender
    pub role: MessageRole,
    /// Content of the message
    pub content: String,
    /// Optional name for function calls
    #[serde(default)]
    pub name: Option<String>,
}

/// Role of a chat message sender.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    /// System message
    System,
    /// User message
    User,
    /// Assistant message
    Assistant,
    /// Function result message
    Function,
}

/// Schema for structured output generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredOutputSchema {
    /// JSON Schema definition
    pub schema: serde_json::Value,
    /// Optional description of the output
    #[serde(default)]
    pub description: Option<String>,
}

/// Authentication credentials for a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderAuth {
    /// API key for the provider
    #[serde(default)]
    pub api_key: Option<String>,
    /// Override the default endpoint
    #[serde(default)]
    pub endpoint: Option<String>,
    /// Additional headers to include in requests
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

impl ProviderAuth {
    /// Create new auth with just an API key.
    pub fn with_api_key(api_key: impl Into<String>) -> Self {
        Self {
            api_key: Some(api_key.into()),
            endpoint: None,
            headers: HashMap::new(),
        }
    }

    /// Create new auth with API key and endpoint override.
    pub fn with_endpoint(api_key: impl Into<String>, endpoint: impl Into<String>) -> Self {
        Self {
            api_key: Some(api_key.into()),
            endpoint: Some(endpoint.into()),
            headers: HashMap::new(),
        }
    }

    /// Create auth for Ollama (no API key needed).
    pub fn for_ollama() -> Self {
        Self {
            api_key: None,
            endpoint: None,
            headers: HashMap::new(),
        }
    }
}

/// Response from a chat completion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    /// The generated message
    pub message: ChatMessage,
    /// Usage statistics
    pub usage: Option<Usage>,
    /// Finish reason
    pub finish_reason: Option<String>,
}

/// Token usage statistics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    /// Number of tokens in the prompt
    pub prompt_tokens: u32,
    /// Number of tokens in the completion
    pub completion_tokens: u32,
    /// Total tokens used
    pub total_tokens: u32,
}

/// Response from structured extraction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredExtractionResponse {
    /// The extracted data (parsed from JSON)
    pub data: serde_json::Value,
    /// Raw text response from the model
    pub raw_response: String,
}

/// Response containing embeddings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingsResponse {
    /// The embeddings
    pub embeddings: Vec<Vec<f32>>,
    /// Model used
    pub model: String,
    /// Usage statistics
    pub usage: Option<Usage>,
}

/// Response from a reranking request.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RerankResponse {
    /// Reranked results
    pub results: Vec<RerankResult>,
}

/// A single reranking result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RerankResult {
    /// Index in the original document list
    pub index: u32,
    /// Relevance score
    pub score: f32,
}

/// Result from testing a provider connection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    /// Whether the connection was successful
    pub success: bool,
    /// Available models from the provider
    pub models: Vec<ModelDescriptor>,
    /// Error message if failed
    #[serde(default)]
    pub error: Option<String>,
    /// Latency in milliseconds
    pub latency_ms: u64,
}
