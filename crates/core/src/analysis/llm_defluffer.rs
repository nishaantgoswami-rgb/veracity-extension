//! Generic LLM-based DeFluffer implementation.
//!
//! This module provides an implementation of the [`DeFluffer`] trait
//! that can use any provider from the [`veracity_core::llm`] layer.

use async_trait::async_trait;
use std::sync::Arc;
use tracing::{debug, instrument};

use super::traits::DeFluffer;
use super::types::{DefluffedContent, DetectedFallacy, FallacyType, PhraseCategory, RemovedPhrase};
use crate::llm::{ChatMessage, InferenceTask, LlmProvider, MessageRole};
use crate::{CoreError, CoreResult};
use serde::Deserialize;

/// LLM-based DeFluffer using any provider.
pub struct LlmDeFluffer {
    provider: Arc<dyn LlmProvider>,
    model: String,
}

impl LlmDeFluffer {
    /// Create a new LlmDeFluffer with the given provider and model.
    pub fn new(provider: Arc<dyn LlmProvider>, model: String) -> Self {
        Self { provider, model }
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
        let json_str = self.extract_json(response)?;

        let parsed: LlmResponse = serde_json::from_str(&json_str).map_err(|e| {
            debug!("Failed to parse LLM response: {}", response);
            CoreError::LlmInference(format!("Failed to parse LLM response: {}", e))
        })?;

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
            .filter(|f| f.confidence >= 0.5)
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

    fn extract_json(&self, response: &str) -> CoreResult<String> {
        let trimmed = response.trim();
        if trimmed.starts_with('{') {
            if let Some(end) = find_matching_brace(trimmed) {
                return Ok(trimmed[..=end].to_string());
            }
        }
        if let Some(start) = trimmed.find("```json") {
            let json_start = start + 7;
            if let Some(end) = trimmed[json_start..].find("```") {
                return Ok(trimmed[json_start..json_start + end].trim().to_string());
            }
        }
        if let Some(start) = trimmed.find("```") {
            let json_start = start + 3;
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
        if let Some(start) = trimmed.find('{') {
            if let Some(end) = find_matching_brace(&trimmed[start..]) {
                return Ok(trimmed[start..=start + end].to_string());
            }
        }
        Err(CoreError::LlmInference(
            "Could not extract valid JSON from LLM response".to_string(),
        ))
    }

    fn parse_quick_score(&self, response: &str) -> CoreResult<f32> {
        let json_str = self.extract_json(response)?;
        let parsed: QuickScoreResponse = serde_json::from_str(&json_str).map_err(|e| {
            CoreError::LlmInference(format!("Failed to parse quick score response: {}", e))
        })?;
        Ok(parsed.emotional_score.clamp(0.0, 1.0))
    }
}

#[async_trait]
impl DeFluffer for LlmDeFluffer {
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

        let task = InferenceTask::Chat {
            messages: vec![ChatMessage {
                role: MessageRole::User,
                content: prompt,
                name: None,
            }],
            temperature: Some(0.0),
            max_tokens: None,
            model: Some(self.model.clone()),
        };

        let response = self
            .provider
            .chat(task)
            .await
            .map_err(|e| CoreError::LlmInference(format!("LLM generation failed: {}", e)))?;

        self.parse_response(&response.message.content, text)
    }

    #[instrument(skip(self, text), fields(text_len = text.len()))]
    async fn quick_emotional_score(&self, text: &str) -> CoreResult<f32> {
        if text.trim().is_empty() {
            return Ok(0.0);
        }

        let prompt = self.build_quick_score_prompt(text);

        let task = InferenceTask::Chat {
            messages: vec![ChatMessage {
                role: MessageRole::User,
                content: prompt,
                name: None,
            }],
            temperature: Some(0.0),
            max_tokens: None,
            model: Some(self.model.clone()),
        };

        let response = self
            .provider
            .chat(task)
            .await
            .map_err(|e| CoreError::LlmInference(format!("LLM generation failed: {}", e)))?;

        self.parse_quick_score(&response.message.content)
    }
}

#[derive(Deserialize)]
struct LlmResponse {
    #[serde(default)]
    #[allow(dead_code)]
    analysis: Option<serde_json::Value>,
    #[serde(default)]
    removed_phrases: Vec<RawRemovedPhrase>,
    #[serde(default)]
    fallacies: Vec<RawFallacy>,
    cleaned_text: String,
    emotional_score: f32,
    #[serde(default)]
    provenance_score: u8,
}

#[derive(Deserialize)]
struct RawRemovedPhrase {
    phrase: String,
    reason: String,
    category: String,
    #[serde(default)]
    position: usize,
}

#[derive(Deserialize)]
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

#[derive(Deserialize)]
struct QuickScoreResponse {
    emotional_score: f32,
}

fn parse_phrase_category(s: &str) -> PhraseCategory {
    match s {
        "EmotionalAdjective" => PhraseCategory::EmotionalAdjective,
        "LoadedAdverb" => PhraseCategory::LoadedAdverb,
        "WeaselWord" => PhraseCategory::WeaselWord,
        "AppealToEmotion" => PhraseCategory::AppealToEmotion,
        "UnattributedClaim" => PhraseCategory::UnattributedClaim,
        _ => PhraseCategory::EmotionalAdjective,
    }
}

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
        _ => FallacyType::AppealToEmotion,
    }
}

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
