//! Text embedding generation using Ollama.
//!
//! Uses Ollama's embedding API to convert text into vector representations
//! for semantic similarity comparison and clustering.

use std::time::Duration;

use async_trait::async_trait;
use ollama_rs::{generation::embeddings::request::GenerateEmbeddingsRequest, Ollama};
use tracing::{debug, instrument};

use super::types::ArticleEmbedding;
use crate::{CoreError, CoreResult};

/// Default Ollama host URL.
pub const DEFAULT_OLLAMA_HOST: &str = "http://localhost";

/// Default Ollama port.
pub const DEFAULT_OLLAMA_PORT: u16 = 11434;

/// Default embedding model.
/// nomic-embed-text is a good choice for semantic similarity.
pub const DEFAULT_EMBEDDING_MODEL: &str = "nomic-embed-text";

/// Default timeout for embedding requests.
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Configuration for the embedding generator.
#[derive(Debug, Clone)]
pub struct EmbedderConfig {
    /// Ollama server host URL.
    pub host: String,
    /// Ollama server port.
    pub port: u16,
    /// Model name for embeddings.
    pub model: String,
    /// Request timeout.
    pub timeout: Duration,
}

impl Default for EmbedderConfig {
    fn default() -> Self {
        Self {
            host: DEFAULT_OLLAMA_HOST.to_string(),
            port: DEFAULT_OLLAMA_PORT,
            model: DEFAULT_EMBEDDING_MODEL.to_string(),
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
        }
    }
}

impl EmbedderConfig {
    /// Create config with a specific model.
    pub fn with_model(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            ..Default::default()
        }
    }
}

/// Trait for generating text embeddings.
#[async_trait]
pub trait EmbeddingGenerator: Send + Sync {
    /// Generate embedding for a single text.
    async fn embed(&self, text: &str) -> CoreResult<Vec<f32>>;

    /// Generate embeddings for multiple texts.
    async fn embed_batch(&self, texts: &[&str]) -> CoreResult<Vec<Vec<f32>>>;

    /// Get the embedding dimension for this model.
    fn dimension(&self) -> usize;
}

/// Ollama-based embedding generator.
pub struct OllamaEmbedder {
    client: Ollama,
    model: String,
    dimension: usize,
}

impl OllamaEmbedder {
    /// Create a new Ollama embedder with default config.
    pub async fn new() -> CoreResult<Self> {
        Self::with_config(EmbedderConfig::default()).await
    }

    /// Create with custom configuration.
    pub async fn with_config(config: EmbedderConfig) -> CoreResult<Self> {
        let client = Ollama::new(config.host.clone(), config.port);

        // Determine embedding dimension by generating a test embedding
        let dimension = Self::probe_dimension(&client, &config.model).await?;

        debug!(
            model = %config.model,
            dimension = dimension,
            "Initialized Ollama embedder"
        );

        Ok(Self {
            client,
            model: config.model,
            dimension,
        })
    }

    /// Probe the embedding dimension by generating a test embedding.
    async fn probe_dimension(client: &Ollama, model: &str) -> CoreResult<usize> {
        let request = GenerateEmbeddingsRequest::new(model.to_string(), "test".into());

        let response = client.generate_embeddings(request).await.map_err(|e| {
            CoreError::Analysis(format!("Failed to probe embedding dimension: {e}"))
        })?;

        Ok(response.embeddings.first().map(|e| e.len()).unwrap_or(768))
    }

    /// Create an ArticleEmbedding from text.
    #[instrument(skip(self, text), fields(article_id = %article_id))]
    pub async fn embed_article(
        &self,
        article_id: &str,
        title: &str,
        text: &str,
    ) -> CoreResult<ArticleEmbedding> {
        // Combine title and text for better semantic representation
        let combined = format!("{}\n\n{}", title, truncate_for_embedding(text));
        let embedding = self.embed(&combined).await?;

        Ok(ArticleEmbedding::new(article_id, title, embedding))
    }
}

#[async_trait]
impl EmbeddingGenerator for OllamaEmbedder {
    #[instrument(skip(self, text))]
    async fn embed(&self, text: &str) -> CoreResult<Vec<f32>> {
        let truncated = truncate_for_embedding(text);

        let request = GenerateEmbeddingsRequest::new(self.model.clone(), truncated.into());

        let response = self
            .client
            .generate_embeddings(request)
            .await
            .map_err(|e| CoreError::Analysis(format!("Embedding generation failed: {e}")))?;

        response
            .embeddings
            .into_iter()
            .next()
            .ok_or_else(|| CoreError::Analysis("No embedding returned".to_string()))
    }

    async fn embed_batch(&self, texts: &[&str]) -> CoreResult<Vec<Vec<f32>>> {
        // Ollama doesn't have native batch embedding, so we do sequential calls
        // TODO: Consider parallelizing with tokio::join! for better performance
        let mut embeddings = Vec::with_capacity(texts.len());
        for text in texts {
            embeddings.push(self.embed(text).await?);
        }
        Ok(embeddings)
    }

    fn dimension(&self) -> usize {
        self.dimension
    }
}

/// Truncate text to fit within embedding model context limits.
/// Most embedding models have ~8k token limit, but we're conservative.
fn truncate_for_embedding(text: &str) -> String {
    const MAX_CHARS: usize = 8000;
    if text.len() <= MAX_CHARS {
        text.to_string()
    } else {
        // Truncate at word boundary
        let truncated = &text[..MAX_CHARS];
        match truncated.rfind(|c: char| c.is_whitespace()) {
            Some(pos) => truncated[..pos].to_string(),
            None => truncated.to_string(),
        }
    }
}

/// Calculate cosine similarity between two embeddings.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }

    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a * norm_b)
    }
}

/// Calculate Euclidean distance between two embeddings.
pub fn euclidean_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return f32::INFINITY;
    }

    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cosine_similarity_identical() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![1.0, 0.0, 0.0];
        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_cosine_similarity_orthogonal() {
        let a = vec![1.0, 0.0, 0.0];
        let b = vec![0.0, 1.0, 0.0];
        assert!((cosine_similarity(&a, &b)).abs() < 0.001);
    }

    #[test]
    fn test_cosine_similarity_opposite() {
        let a = vec![1.0, 0.0];
        let b = vec![-1.0, 0.0];
        assert!((cosine_similarity(&a, &b) + 1.0).abs() < 0.001);
    }

    #[test]
    fn test_euclidean_distance() {
        let a = vec![0.0, 0.0];
        let b = vec![3.0, 4.0];
        assert!((euclidean_distance(&a, &b) - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_truncate_short_text() {
        let text = "Short text";
        assert_eq!(truncate_for_embedding(text), text);
    }

    #[test]
    fn test_truncate_long_text() {
        let text = "a ".repeat(5000);
        let truncated = truncate_for_embedding(&text);
        assert!(truncated.len() <= 8000);
    }
}
