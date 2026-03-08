//! Mock DeFluffer implementation for testing and development.

use async_trait::async_trait;

use super::traits::DeFluffer;
use super::types::{DefluffedContent, DetectedFallacy, FallacyType, PhraseCategory, RemovedPhrase};
use crate::CoreResult;

/// Mock DeFluffer that uses simple pattern matching.
///
/// This is a placeholder implementation for testing. Production use
/// should replace this with an LLM-based implementation using `ollama-rs`.
pub struct MockDeFluffer {
    /// Emotional adjectives to flag
    emotional_adjectives: Vec<&'static str>,
    /// Loaded adverbs to flag
    loaded_adverbs: Vec<&'static str>,
}

impl MockDeFluffer {
    /// Create a new mock defluffer with default word lists.
    pub fn new() -> Self {
        Self {
            emotional_adjectives: vec![
                "controversial",
                "shocking",
                "outrageous",
                "stunning",
                "devastating",
                "horrific",
                "explosive",
                "bombshell",
                "slam",
                "blast",
                "rip",
                "destroy",
                "savage",
            ],
            loaded_adverbs: vec![
                "supposedly",
                "reportedly",
                "allegedly",
                "purportedly",
                "seemingly",
                "apparently",
                "evidently",
            ],
        }
    }
}

impl Default for MockDeFluffer {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl DeFluffer for MockDeFluffer {
    async fn defluff(&self, text: &str) -> CoreResult<DefluffedContent> {
        let mut removed_phrases = Vec::new();
        let mut cleaned = text.to_string();
        let lower_text = text.to_lowercase();

        // Find emotional adjectives
        for adj in &self.emotional_adjectives {
            if let Some(pos) = lower_text.find(adj) {
                removed_phrases.push(RemovedPhrase {
                    phrase: adj.to_string(),
                    reason: format!("Emotionally charged adjective: '{}'", adj),
                    category: PhraseCategory::EmotionalAdjective,
                    position: pos,
                });
                // Simple removal (case-insensitive would need more work)
                cleaned = cleaned.replace(adj, "");
            }
        }

        // Find loaded adverbs
        for adv in &self.loaded_adverbs {
            if let Some(pos) = lower_text.find(adv) {
                removed_phrases.push(RemovedPhrase {
                    phrase: adv.to_string(),
                    reason: format!("Loaded adverb suggesting uncertainty: '{}'", adv),
                    category: PhraseCategory::LoadedAdverb,
                    position: pos,
                });
                cleaned = cleaned.replace(adv, "");
            }
        }

        // Simple fallacy detection (very basic)
        let mut fallacies = Vec::new();

        // Check for ad hominem patterns
        let ad_hominem_patterns = ["is a liar", "can't be trusted", "is corrupt"];
        for pattern in ad_hominem_patterns {
            if lower_text.contains(pattern) {
                fallacies.push(DetectedFallacy {
                    fallacy_type: FallacyType::AdHominem,
                    text: pattern.to_string(),
                    explanation: "Attacks character rather than addressing the argument"
                        .to_string(),
                    confidence: 0.6,
                });
            }
        }

        // Check for appeal to authority without evidence
        if lower_text.contains("experts say") && !lower_text.contains("study") {
            fallacies.push(DetectedFallacy {
                fallacy_type: FallacyType::AppealToAuthority,
                text: "experts say".to_string(),
                explanation: "Cites unnamed experts without supporting evidence".to_string(),
                confidence: 0.5,
            });
        }

        // Calculate emotional score based on findings
        let emotional_score = if removed_phrases.is_empty() {
            0.0
        } else {
            (removed_phrases.len() as f32 / 10.0).min(1.0)
        };

        // Clean up extra whitespace
        cleaned = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");

        Ok(DefluffedContent {
            original: text.to_string(),
            cleaned,
            removed_phrases,
            fallacies,
            emotional_score,
            provenance_score: 50,
        })
    }

    async fn quick_emotional_score(&self, text: &str) -> CoreResult<f32> {
        let lower_text = text.to_lowercase();
        let mut score: f32 = 0.0;

        for adj in &self.emotional_adjectives {
            if lower_text.contains(adj) {
                score += 0.15;
            }
        }

        for adv in &self.loaded_adverbs {
            if lower_text.contains(adv) {
                score += 0.1;
            }
        }

        Ok(score.min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_mock_defluffer_finds_adjectives() {
        let defluffer = MockDeFluffer::new();
        let text = "The controversial proposal sparked outrageous debate.";

        let result = defluffer.defluff(text).await.unwrap();

        assert!(result
            .removed_phrases
            .iter()
            .any(|p| p.phrase == "controversial"));
        assert!(result
            .removed_phrases
            .iter()
            .any(|p| p.phrase == "outrageous"));
        assert!(result.emotional_score > 0.0);
    }

    #[tokio::test]
    async fn test_mock_defluffer_finds_adverbs() {
        let defluffer = MockDeFluffer::new();
        let text = "He reportedly said the statement was allegedly false.";

        let result = defluffer.defluff(text).await.unwrap();

        assert!(result
            .removed_phrases
            .iter()
            .any(|p| p.phrase == "reportedly"));
        assert!(result
            .removed_phrases
            .iter()
            .any(|p| p.phrase == "allegedly"));
    }

    #[tokio::test]
    async fn test_mock_defluffer_neutral_text() {
        let defluffer = MockDeFluffer::new();
        let text = "The bill was introduced on Monday. It contains five provisions.";

        let result = defluffer.defluff(text).await.unwrap();

        assert!(result.removed_phrases.is_empty());
        assert_eq!(result.emotional_score, 0.0);
    }

    #[tokio::test]
    async fn test_quick_emotional_score() {
        let defluffer = MockDeFluffer::new();

        let neutral = defluffer
            .quick_emotional_score("The meeting was held.")
            .await
            .unwrap();
        let emotional = defluffer
            .quick_emotional_score("The shocking scandal was devastating.")
            .await
            .unwrap();

        assert_eq!(neutral, 0.0);
        assert!(emotional > 0.0);
    }
}
