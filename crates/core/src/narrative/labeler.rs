//! Automatic narrative cluster labeling using LLM.
//!
//! Generates human-readable labels and descriptions for narrative clusters
//! based on representative article titles and content.

use ollama_rs::{generation::completion::request::GenerationRequest, Ollama};
use tracing::{debug, instrument};

use super::types::NarrativeCluster;
use crate::{CoreError, CoreResult};

/// Default model for labeling.
pub const DEFAULT_LABEL_MODEL: &str = "qwen2.5-coder:7b";

/// Configuration for the cluster labeler.
#[derive(Debug, Clone)]
pub struct LabelerConfig {
    /// Ollama server host.
    pub host: String,
    /// Ollama server port.
    pub port: u16,
    /// Model to use for label generation.
    pub model: String,
}

impl Default for LabelerConfig {
    fn default() -> Self {
        Self {
            host: "http://localhost".to_string(),
            port: 11434,
            model: DEFAULT_LABEL_MODEL.to_string(),
        }
    }
}

/// Generates labels for narrative clusters using LLM.
pub struct ClusterLabeler {
    client: Ollama,
    model: String,
}

impl ClusterLabeler {
    /// Create a new labeler with default configuration.
    pub fn new() -> Self {
        Self::with_config(LabelerConfig::default())
    }

    /// Create with custom configuration.
    pub fn with_config(config: LabelerConfig) -> Self {
        let client = Ollama::new(config.host, config.port);
        Self {
            client,
            model: config.model,
        }
    }

    /// Generate a label for a cluster based on its representative titles.
    #[instrument(skip(self, titles))]
    pub async fn generate_label(&self, titles: &[String]) -> CoreResult<String> {
        if titles.is_empty() {
            return Ok("Miscellaneous".to_string());
        }

        let titles_text = titles
            .iter()
            .take(5) // Use up to 5 representative titles
            .map(|t| format!("- {}", t))
            .collect::<Vec<_>>()
            .join("\n");

        let prompt = format!(
            r#"You are analyzing news article clusters. Given these article titles from a cluster, generate a SHORT label (2-5 words) that describes the common narrative or theme.

Article titles:
{}

Respond with ONLY the label, nothing else. Examples of good labels:
- "Climate Change Policy"
- "Election Coverage"  
- "Tech Industry Layoffs"
- "Middle East Conflict"
- "Economic Recovery"

Label:"#,
            titles_text
        );

        let request = GenerationRequest::new(self.model.clone(), prompt);

        let response = self
            .client
            .generate(request)
            .await
            .map_err(|e| CoreError::LlmInference(format!("Label generation failed: {e}")))?;

        let label = response
            .response
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();

        // Truncate if too long
        let label = if label.len() > 50 {
            label[..50].to_string()
        } else {
            label
        };

        debug!(label = %label, "Generated cluster label");
        Ok(label)
    }

    /// Generate a longer description for a cluster.
    #[instrument(skip(self, titles))]
    pub async fn generate_description(&self, titles: &[String]) -> CoreResult<String> {
        if titles.is_empty() {
            return Ok(String::new());
        }

        let titles_text = titles
            .iter()
            .take(5)
            .map(|t| format!("- {}", t))
            .collect::<Vec<_>>()
            .join("\n");

        let prompt = format!(
            r#"You are analyzing news article clusters. Given these article titles from a cluster, write a ONE sentence description of what this narrative cluster covers.

Article titles:
{}

Description:"#,
            titles_text
        );

        let request = GenerationRequest::new(self.model.clone(), prompt);

        let response =
            self.client.generate(request).await.map_err(|e| {
                CoreError::LlmInference(format!("Description generation failed: {e}"))
            })?;

        let description = response.response.trim().to_string();

        // Truncate if too long
        let description = if description.len() > 200 {
            format!("{}...", &description[..197])
        } else {
            description
        };

        Ok(description)
    }

    /// Label all clusters in a result set.
    pub async fn label_clusters(&self, clusters: &mut [NarrativeCluster]) -> CoreResult<()> {
        for cluster in clusters.iter_mut() {
            if !cluster.representative_titles.is_empty() {
                cluster.label = self.generate_label(&cluster.representative_titles).await?;

                // Optionally generate description for larger clusters
                if cluster.size() >= 3 {
                    if let Ok(desc) = self
                        .generate_description(&cluster.representative_titles)
                        .await
                    {
                        cluster.description = Some(desc);
                    }
                }
            }
        }
        Ok(())
    }
}

impl Default for ClusterLabeler {
    fn default() -> Self {
        Self::new()
    }
}

/// Generate a simple heuristic label without LLM (fallback).
pub fn heuristic_label(titles: &[String]) -> String {
    if titles.is_empty() {
        return "Miscellaneous".to_string();
    }

    // Find common words across titles
    let mut word_counts: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();

    let stop_words = [
        "the", "a", "an", "and", "or", "but", "in", "on", "at", "to", "for", "of", "with", "by",
        "is", "are", "was", "were", "be", "been", "being", "have", "has", "had", "do", "does",
        "did", "will", "would", "could", "should", "may", "might", "must", "shall", "can", "this",
        "that", "these", "those", "it", "its", "as", "from", "about", "into", "through", "after",
        "before", "above", "below", "between", "under", "over", "new", "says", "said",
    ];

    for title in titles {
        let words: Vec<String> = title
            .to_lowercase()
            .split_whitespace()
            .filter(|w| w.len() > 2)
            .filter(|w| !stop_words.contains(w))
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_string())
            .filter(|w| !w.is_empty())
            .collect();

        for word in words {
            *word_counts.entry(word).or_insert(0) += 1;
        }
    }

    // Get top 2-3 most common words
    let mut words: Vec<_> = word_counts.into_iter().collect();
    words.sort_by(|a, b| b.1.cmp(&a.1));

    let top_words: Vec<String> = words
        .into_iter()
        .take(3)
        .filter(|(_, count)| *count > 1) // Only include words appearing multiple times
        .map(|(word, _)| capitalize_first(&word))
        .collect();

    if top_words.is_empty() {
        // Fallback to first title's first few words
        titles
            .first()
            .map(|t| t.split_whitespace().take(3).collect::<Vec<_>>().join(" "))
            .unwrap_or_else(|| "Narrative".to_string())
    } else {
        top_words.join(" ")
    }
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heuristic_label_empty() {
        assert_eq!(heuristic_label(&[]), "Miscellaneous");
    }

    #[test]
    fn test_heuristic_label_common_words() {
        let titles = vec![
            "Climate Change Report Released".to_string(),
            "New Climate Study Shows Warming".to_string(),
            "Climate Scientists Warn of Crisis".to_string(),
        ];
        let label = heuristic_label(&titles);
        assert!(label.to_lowercase().contains("climate"));
    }

    #[test]
    fn test_capitalize_first() {
        assert_eq!(capitalize_first("hello"), "Hello");
        assert_eq!(capitalize_first("HELLO"), "HELLO");
        assert_eq!(capitalize_first(""), "");
    }

    #[tokio::test]
    #[ignore = "Requires running Ollama instance"]
    async fn test_generate_label() {
        let labeler = ClusterLabeler::new();
        let titles = vec![
            "Climate Change Report Released".to_string(),
            "Global Warming Study Published".to_string(),
        ];
        let label = labeler.generate_label(&titles).await.unwrap();
        assert!(!label.is_empty());
    }
}
