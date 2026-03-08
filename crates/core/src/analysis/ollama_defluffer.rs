//! Ollama-based DeFluffer implementation using local LLMs.
//!
//! This module provides the production implementation of the [`DeFluffer`] trait
//! using `ollama-rs` for local LLM inference. It analyzes text to identify
//! emotional language, detect logical fallacies, and produce cleaned neutral text.

use std::time::Duration;

use async_trait::async_trait;
use ollama_rs::{generation::completion::request::GenerationRequest, Ollama};
use serde::Deserialize;
use tracing::{debug, instrument, warn};

use super::traits::DeFluffer;
use super::types::{DefluffedContent, DetectedFallacy, FallacyType, PhraseCategory, RemovedPhrase};
use crate::{CoreError, CoreResult};

/// Default Ollama host URL.
pub const DEFAULT_OLLAMA_HOST: &str = "http://localhost";

/// Default Ollama port.
pub const DEFAULT_OLLAMA_PORT: u16 = 11434;

/// Default model for de-fluffing analysis.
pub const DEFAULT_MODEL: &str = "qwen2.5-coder:7b";

/// Default timeout for LLM requests in seconds.
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Configuration for the Ollama DeFluffer.
#[derive(Debug, Clone)]
pub struct OllamaDeFlufferConfig {
    /// Ollama server host URL (without port).
    pub host: String,
    /// Ollama server port.
    pub port: u16,
    /// Model name to use for inference.
    pub model: String,
    /// Request timeout duration.
    pub timeout: Duration,
}

impl Default for OllamaDeFlufferConfig {
    fn default() -> Self {
        Self {
            host: DEFAULT_OLLAMA_HOST.to_string(),
            port: DEFAULT_OLLAMA_PORT,
            model: DEFAULT_MODEL.to_string(),
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
        }
    }
}

impl OllamaDeFlufferConfig {
    /// Create a new configuration with the specified model.
    pub fn with_model(model: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            ..Default::default()
        }
    }

    /// Set the Ollama host URL.
    pub fn host(mut self, host: impl Into<String>) -> Self {
        self.host = host.into();
        self
    }

    /// Set the Ollama port.
    pub fn port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    /// Set the request timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }
}

/// LLM-based DeFluffer using Ollama for local inference.
///
/// This implementation uses chain-of-thought prompting to analyze text for:
/// - Emotionally charged language
/// - Logical fallacies
/// - Bias indicators
///
/// The LLM produces a structured JSON response that is parsed into
/// [`DefluffedContent`].
///
/// # Example
///
/// ```ignore
/// use veracity_core::analysis::OllamaDeFluffer;
///
/// let defluffer = OllamaDeFluffer::new();
/// let result = defluffer.defluff("The shocking scandal rocked the nation!").await?;
/// println!("Emotional score: {}", result.emotional_score);
/// ```
pub struct OllamaDeFluffer {
    client: Ollama,
    config: OllamaDeFlufferConfig,
}

impl OllamaDeFluffer {
    /// Create a new OllamaDeFluffer with default configuration.
    pub fn new() -> Self {
        Self::with_config(OllamaDeFlufferConfig::default())
    }

    /// Create a new OllamaDeFluffer with custom configuration.
    pub fn with_config(config: OllamaDeFlufferConfig) -> Self {
        let client = Ollama::new(config.host.clone(), config.port);
        Self { client, config }
    }

    /// Create a new OllamaDeFluffer with a specific model.
    pub fn with_model(model: impl Into<String>) -> Self {
        Self::with_config(OllamaDeFlufferConfig::with_model(model))
    }

    /// Build the analysis prompt for the LLM.
    fn build_prompt(&self, text: &str) -> String {
        format!(
            r#"You are an expert media analyst specializing in detecting emotional manipulation and logical fallacies in news articles.

Analyze the following text and provide a detailed breakdown. Think step by step:

1. First, identify any emotionally charged words or phrases (adjectives, adverbs, loaded language)
2. Then, look for logical fallacies in the arguments presented
3. Finally, rewrite the text in neutral, factual language

TEXT TO ANALYZE:
```
{text}
```

Respond ONLY with valid JSON in this exact format (no markdown, no explanation outside JSON):
{{
  "analysis": {{
    "step1_emotional_language": "Your reasoning about emotional language found",
    "step2_fallacy_detection": "Your reasoning about any fallacies found",
    "step3_neutralization": "Your approach to creating neutral text"
  }},
  "removed_phrases": [
    {{
      "phrase": "the exact phrase",
      "reason": "why it's problematic",
      "category": "EmotionalAdjective|LoadedAdverb|WeaselWord|AppealToEmotion|UnattributedClaim",
      "position": 0
    }}
  ],
  "fallacies": [
    {{
      "fallacy_type": "AdHominem|StrawMan|AppealToAuthority|BeggingTheQuestion|FalseDichotomy|FalseCause|Bandwagon|WeakAnalogy|AppealToEmotion|CircularReasoning",
      "text": "the text containing the fallacy",
      "explanation": "why this is a fallacy",
      "confidence": 0.8
    }}
  ],
  "cleaned_text": "The neutralized version of the text",
  "emotional_score": 0.5,
  "provenance_score": 75
}}

IMPORTANT RULES:
- emotional_score must be a number between 0.0 (completely neutral) and 1.0 (highly emotional)
- provenance_score must be a number between 0 (no source attribution) and 100 (excellent source attribution)
- confidence must be a number between 0.0 and 1.0
- position should be the approximate character offset in the original text
- Only include fallacies you are reasonably confident about (>0.5 confidence)
- The cleaned_text should preserve all factual information while removing emotional language
- If the text is already neutral, return empty arrays and emotional_score of 0.0
- provenance_score is based on: named sources, direct quotes, official documents, verifiable citations

FALLACY DEFINITIONS:
- AdHominem: Attacking the person rather than their argument
- StrawMan: Misrepresenting someone's argument to make it easier to attack
- AppealToAuthority: Citing authority without supporting evidence ("experts say" without naming them)
- BeggingTheQuestion: Assuming the conclusion in the premise
- FalseDichotomy: Presenting only two options when more exist
- FalseCause: Assuming causation from correlation
- Bandwagon: Arguing something is true because many believe it
- WeakAnalogy: Drawing conclusions from a flawed comparison
- AppealToEmotion: Using emotional manipulation instead of logic
- CircularReasoning: Using the conclusion as a premise"#
        )
    }

    /// Build a quick scoring prompt for fast emotional analysis.
    fn build_quick_score_prompt(&self, text: &str) -> String {
        format!(
            r#"Rate the emotional intensity of this text on a scale from 0.0 (neutral/factual) to 1.0 (highly emotional/manipulative).

TEXT:
```
{text}
```

Respond with ONLY a JSON object in this exact format:
{{"emotional_score": 0.5, "reason": "brief explanation"}}

Consider: loaded adjectives, sensationalist language, appeal to emotions, bias indicators."#
        )
    }

    /// Parse the LLM response into structured data.
    fn parse_response(&self, response: &str, original: &str) -> CoreResult<DefluffedContent> {
        // Try to extract JSON from the response (LLMs sometimes add text before/after)
        let json_str = self.extract_json(response)?;

        let parsed: LlmResponse = serde_json::from_str(&json_str).map_err(|e| {
            debug!("Failed to parse LLM response: {}", response);
            CoreError::LlmInference(format!("Failed to parse LLM response: {}", e))
        })?;

        // Convert to our domain types
        let removed_phrases = parsed
            .removed_phrases
            .into_iter()
            .map(|p| RemovedPhrase {
                phrase: p.phrase,
                reason: p.reason,
                category: parse_phrase_category(&p.category),
                position: p.position,
            })
            .collect();

        let fallacies = parsed
            .fallacies
            .into_iter()
            .filter(|f| f.confidence >= 0.5) // Only include confident detections
            .map(|f| DetectedFallacy {
                fallacy_type: parse_fallacy_type(&f.fallacy_type),
                text: f.text,
                explanation: f.explanation,
                confidence: f.confidence.clamp(0.0, 1.0),
            })
            .collect();

        Ok(DefluffedContent {
            original: original.to_string(),
            cleaned: parsed.cleaned_text,
            removed_phrases,
            fallacies,
            emotional_score: parsed.emotional_score.clamp(0.0, 1.0),
            provenance_score: parsed.provenance_score.clamp(0, 100),
        })
    }

    /// Extract JSON from LLM response, handling common formatting issues.
    fn extract_json(&self, response: &str) -> CoreResult<String> {
        let trimmed = response.trim();

        // If it starts with '{', assume it's already JSON
        if trimmed.starts_with('{') {
            // Find the matching closing brace
            if let Some(end) = find_matching_brace(trimmed) {
                return Ok(trimmed[..=end].to_string());
            }
        }

        // Try to find JSON block in markdown code fence
        if let Some(start) = trimmed.find("```json") {
            let json_start = start + 7;
            if let Some(end) = trimmed[json_start..].find("```") {
                return Ok(trimmed[json_start..json_start + end].trim().to_string());
            }
        }

        // Try to find JSON block in generic code fence
        if let Some(start) = trimmed.find("```") {
            let json_start = start + 3;
            // Skip the language identifier if present
            let content_start = trimmed[json_start..]
                .find('\n')
                .map(|i| json_start + i + 1)
                .unwrap_or(json_start);
            if let Some(end) = trimmed[content_start..].find("```") {
                return Ok(trimmed[content_start..content_start + end]
                    .trim()
                    .to_string());
            }
        }

        // Try to find a JSON object anywhere in the response
        if let Some(start) = trimmed.find('{') {
            if let Some(end) = find_matching_brace(&trimmed[start..]) {
                return Ok(trimmed[start..=start + end].to_string());
            }
        }

        Err(CoreError::LlmInference(
            "Could not extract valid JSON from LLM response".to_string(),
        ))
    }

    /// Parse quick score response.
    fn parse_quick_score(&self, response: &str) -> CoreResult<f32> {
        let json_str = self.extract_json(response)?;
        let parsed: QuickScoreResponse = serde_json::from_str(&json_str).map_err(|e| {
            CoreError::LlmInference(format!("Failed to parse quick score response: {}", e))
        })?;
        Ok(parsed.emotional_score.clamp(0.0, 1.0))
    }
}

impl Default for OllamaDeFluffer {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl DeFluffer for OllamaDeFluffer {
    #[instrument(skip(self, text), fields(text_len = text.len()))]
    async fn defluff(&self, text: &str) -> CoreResult<DefluffedContent> {
        if text.trim().is_empty() {
            return Ok(DefluffedContent {
                original: text.to_string(),
                cleaned: text.to_string(),
                removed_phrases: vec![],
                fallacies: vec![],
                emotional_score: 0.0,
                provenance_score: 0,
            });
        }

        let prompt = self.build_prompt(text);
        debug!("Sending defluff request to Ollama");

        let request = GenerationRequest::new(self.config.model.clone(), prompt);

        let response = tokio::time::timeout(self.config.timeout, self.client.generate(request))
            .await
            .map_err(|_| {
                CoreError::LlmInference(format!(
                    "Ollama request timed out after {:?}",
                    self.config.timeout
                ))
            })?
            .map_err(|e| CoreError::LlmInference(format!("Ollama generation failed: {}", e)))?;

        debug!("Received response from Ollama, parsing...");
        self.parse_response(&response.response, text)
    }

    #[instrument(skip(self, text), fields(text_len = text.len()))]
    async fn quick_emotional_score(&self, text: &str) -> CoreResult<f32> {
        if text.trim().is_empty() {
            return Ok(0.0);
        }

        let prompt = self.build_quick_score_prompt(text);
        debug!("Sending quick score request to Ollama");

        let request = GenerationRequest::new(self.config.model.clone(), prompt);

        let response = tokio::time::timeout(
            Duration::from_secs(10), // Shorter timeout for quick scoring
            self.client.generate(request),
        )
        .await
        .map_err(|_| CoreError::LlmInference("Quick score request timed out".to_string()))?
        .map_err(|e| CoreError::LlmInference(format!("Ollama generation failed: {}", e)))?;

        self.parse_quick_score(&response.response)
    }
}

// ============================================================================
// Helper types for JSON parsing
// ============================================================================

/// Internal structure for parsing LLM responses.
#[derive(Debug, Deserialize)]
struct LlmResponse {
    /// Chain-of-thought analysis steps (captured but not used directly).
    #[serde(default)]
    #[allow(dead_code)]
    analysis: Option<AnalysisSteps>,
    #[serde(default)]
    removed_phrases: Vec<RawRemovedPhrase>,
    #[serde(default)]
    fallacies: Vec<RawFallacy>,
    cleaned_text: String,
    emotional_score: f32,
    #[serde(default)]
    provenance_score: u8,
}

/// Chain-of-thought analysis steps from the LLM.
/// These are captured for debugging but not directly used in output.
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct AnalysisSteps {
    #[serde(default)]
    step1_emotional_language: String,
    #[serde(default)]
    step2_fallacy_detection: String,
    #[serde(default)]
    step3_neutralization: String,
}

#[derive(Debug, Deserialize)]
struct RawRemovedPhrase {
    phrase: String,
    reason: String,
    category: String,
    #[serde(default)]
    position: usize,
}

#[derive(Debug, Deserialize)]
struct RawFallacy {
    fallacy_type: String,
    text: String,
    explanation: String,
    #[serde(default = "default_confidence")]
    confidence: f32,
}

fn default_confidence() -> f32 {
    0.5
}

#[derive(Debug, Deserialize)]
struct QuickScoreResponse {
    emotional_score: f32,
    /// Reason for the score (captured for debugging).
    #[serde(default)]
    #[allow(dead_code)]
    reason: String,
}

// ============================================================================
// Helper functions
// ============================================================================

/// Parse phrase category from string, with fallback.
fn parse_phrase_category(s: &str) -> PhraseCategory {
    match s {
        "EmotionalAdjective" => PhraseCategory::EmotionalAdjective,
        "LoadedAdverb" => PhraseCategory::LoadedAdverb,
        "WeaselWord" => PhraseCategory::WeaselWord,
        "AppealToEmotion" => PhraseCategory::AppealToEmotion,
        "UnattributedClaim" => PhraseCategory::UnattributedClaim,
        _ => {
            warn!(
                "Unknown phrase category '{}', defaulting to EmotionalAdjective",
                s
            );
            PhraseCategory::EmotionalAdjective
        }
    }
}

/// Parse fallacy type from string, with fallback.
fn parse_fallacy_type(s: &str) -> FallacyType {
    match s {
        "AdHominem" => FallacyType::AdHominem,
        "StrawMan" => FallacyType::StrawMan,
        "AppealToAuthority" => FallacyType::AppealToAuthority,
        "BeggingTheQuestion" => FallacyType::BeggingTheQuestion,
        "FalseDichotomy" => FallacyType::FalseDichotomy,
        "FalseCause" => FallacyType::FalseCause,
        "Bandwagon" => FallacyType::Bandwagon,
        "WeakAnalogy" => FallacyType::WeakAnalogy,
        "AppealToEmotion" => FallacyType::AppealToEmotion,
        "CircularReasoning" => FallacyType::CircularReasoning,
        _ => {
            warn!(
                "Unknown fallacy type '{}', defaulting to AppealToEmotion",
                s
            );
            FallacyType::AppealToEmotion
        }
    }
}

/// Find the index of the matching closing brace for a JSON object.
fn find_matching_brace(s: &str) -> Option<usize> {
    let mut depth = 0;
    let mut in_string = false;
    let mut escape_next = false;

    for (i, c) in s.char_indices() {
        if escape_next {
            escape_next = false;
            continue;
        }

        match c {
            '\\' if in_string => escape_next = true,
            '"' => in_string = !in_string,
            '{' if !in_string => depth += 1,
            '}' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_defaults() {
        let config = OllamaDeFlufferConfig::default();
        assert_eq!(config.host, DEFAULT_OLLAMA_HOST);
        assert_eq!(config.port, DEFAULT_OLLAMA_PORT);
        assert_eq!(config.model, DEFAULT_MODEL);
        assert_eq!(config.timeout, Duration::from_secs(DEFAULT_TIMEOUT_SECS));
    }

    #[test]
    fn test_config_builder() {
        let config = OllamaDeFlufferConfig::with_model("llama3.2:3b")
            .host("http://custom-host")
            .port(8080)
            .timeout(Duration::from_secs(60));

        assert_eq!(config.model, "llama3.2:3b");
        assert_eq!(config.host, "http://custom-host");
        assert_eq!(config.port, 8080);
        assert_eq!(config.timeout, Duration::from_secs(60));
    }

    #[test]
    fn test_parse_phrase_category() {
        assert_eq!(
            parse_phrase_category("EmotionalAdjective"),
            PhraseCategory::EmotionalAdjective
        );
        assert_eq!(
            parse_phrase_category("LoadedAdverb"),
            PhraseCategory::LoadedAdverb
        );
        assert_eq!(
            parse_phrase_category("WeaselWord"),
            PhraseCategory::WeaselWord
        );
        // Unknown should default to EmotionalAdjective
        assert_eq!(
            parse_phrase_category("Unknown"),
            PhraseCategory::EmotionalAdjective
        );
    }

    #[test]
    fn test_parse_fallacy_type() {
        assert_eq!(parse_fallacy_type("AdHominem"), FallacyType::AdHominem);
        assert_eq!(parse_fallacy_type("StrawMan"), FallacyType::StrawMan);
        assert_eq!(
            parse_fallacy_type("AppealToAuthority"),
            FallacyType::AppealToAuthority
        );
        // Unknown should default to AppealToEmotion
        assert_eq!(parse_fallacy_type("Unknown"), FallacyType::AppealToEmotion);
    }

    #[test]
    fn test_find_matching_brace() {
        assert_eq!(find_matching_brace("{}"), Some(1));
        assert_eq!(find_matching_brace("{\"key\": \"value\"}"), Some(15));
        assert_eq!(find_matching_brace("{\"nested\": {\"a\": 1}}"), Some(19));
        assert_eq!(find_matching_brace("{\"escaped\": \"}\"}"), Some(15));
        assert_eq!(find_matching_brace("{unclosed"), None);
    }

    #[test]
    fn test_extract_json() {
        let defluffer = OllamaDeFluffer::new();

        // Direct JSON
        let result = defluffer.extract_json("{\"key\": \"value\"}").unwrap();
        assert_eq!(result, "{\"key\": \"value\"}");

        // JSON with surrounding text
        let result = defluffer
            .extract_json("Here is the result: {\"key\": \"value\"} and more text")
            .unwrap();
        assert_eq!(result, "{\"key\": \"value\"}");

        // JSON in code fence
        let result = defluffer
            .extract_json("```json\n{\"key\": \"value\"}\n```")
            .unwrap();
        assert_eq!(result, "{\"key\": \"value\"}");
    }

    #[test]
    fn test_parse_response() {
        let defluffer = OllamaDeFluffer::new();
        let original = "The shocking scandal was devastating.";

        let llm_response = r#"{
            "analysis": {
                "step1_emotional_language": "Found 'shocking' and 'devastating'",
                "step2_fallacy_detection": "No fallacies detected",
                "step3_neutralization": "Removed emotional adjectives"
            },
            "removed_phrases": [
                {
                    "phrase": "shocking",
                    "reason": "Emotionally charged adjective",
                    "category": "EmotionalAdjective",
                    "position": 4
                }
            ],
            "fallacies": [],
            "cleaned_text": "The scandal was significant.",
            "emotional_score": 0.6
        }"#;

        let result = defluffer.parse_response(llm_response, original).unwrap();

        assert_eq!(result.original, original);
        assert_eq!(result.cleaned, "The scandal was significant.");
        assert_eq!(result.removed_phrases.len(), 1);
        assert_eq!(result.removed_phrases[0].phrase, "shocking");
        assert!((result.emotional_score - 0.6).abs() < 0.01);
    }

    #[test]
    fn test_parse_quick_score() {
        let defluffer = OllamaDeFluffer::new();

        let response = r#"{"emotional_score": 0.75, "reason": "Contains sensationalist language"}"#;
        let score = defluffer.parse_quick_score(response).unwrap();
        assert!((score - 0.75).abs() < 0.01);
    }

    #[tokio::test]
    async fn test_empty_text() {
        let defluffer = OllamaDeFluffer::new();
        let result = defluffer.defluff("").await.unwrap();

        assert!(result.cleaned.is_empty());
        assert!(result.removed_phrases.is_empty());
        assert!(result.fallacies.is_empty());
        assert_eq!(result.emotional_score, 0.0);
    }

    #[tokio::test]
    async fn test_whitespace_only() {
        let defluffer = OllamaDeFluffer::new();
        let result = defluffer.defluff("   \n\t  ").await.unwrap();

        assert_eq!(result.emotional_score, 0.0);
    }
}
