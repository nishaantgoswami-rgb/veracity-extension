//! Mock FactExtractor implementation for testing and development.

use async_trait::async_trait;

use super::traits::FactExtractor;
use super::types::{ExtractedFact, FactConfidence, HearsayIndicator, HearsayType};
use crate::CoreResult;

/// Mock FactExtractor that uses simple pattern matching.
///
/// This is a placeholder implementation for testing. Production use
/// should replace this with an LLM-based implementation using `ollama-rs`.
pub struct MockFactExtractor {
    /// Hearsay indicator phrases to detect
    hearsay_indicators: Vec<(&'static str, HearsayType)>,
}

impl MockFactExtractor {
    /// Create a new mock fact extractor.
    pub fn new() -> Self {
        Self {
            hearsay_indicators: vec![
                ("sources say", HearsayType::AnonymousSource),
                ("sources familiar with", HearsayType::AnonymousSource),
                ("anonymous sources", HearsayType::AnonymousSource),
                ("reportedly", HearsayType::Reportedly),
                ("allegedly", HearsayType::Reportedly),
                ("according to sources", HearsayType::UnnamedOfficial),
                ("officials say", HearsayType::UnnamedOfficial),
                ("some say", HearsayType::WeaselPhrase),
                ("many believe", HearsayType::WeaselPhrase),
                ("it is believed", HearsayType::PassiveVoiceHedge),
                ("it is thought", HearsayType::PassiveVoiceHedge),
            ],
        }
    }

    /// Simple sentence splitter (production would use better NLP).
    fn split_sentences(text: &str) -> Vec<&str> {
        text.split(['.', '!', '?'])
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Detect hearsay indicators in a sentence.
    fn detect_hearsay(&self, sentence: &str) -> Vec<HearsayIndicator> {
        let lower = sentence.to_lowercase();
        self.hearsay_indicators
            .iter()
            .filter(|(phrase, _)| lower.contains(phrase))
            .map(|(phrase, indicator_type)| HearsayIndicator {
                phrase: phrase.to_string(),
                indicator_type: *indicator_type,
            })
            .collect()
    }

    /// Determine confidence based on sentence characteristics.
    fn determine_confidence(&self, sentence: &str, hearsay_count: usize) -> FactConfidence {
        let lower = sentence.to_lowercase();

        if hearsay_count > 0 {
            return FactConfidence::Low;
        }

        // Check for direct quotes
        if sentence.contains('"') && (lower.contains("said") || lower.contains("stated")) {
            return FactConfidence::High;
        }

        // Check for document references
        if lower.contains("document") || lower.contains("report") || lower.contains("study") {
            return FactConfidence::High;
        }

        // Check for official sources
        if lower.contains(".gov") || lower.contains("official") {
            return FactConfidence::VeryHigh;
        }

        FactConfidence::Medium
    }

    /// Very basic SVO extraction (production would use proper NLP/LLM).
    fn extract_svo(&self, sentence: &str) -> Option<(String, String, String)> {
        // This is a very naive implementation
        // Real implementation would use dependency parsing or LLM

        let words: Vec<&str> = sentence.split_whitespace().collect();
        if words.len() < 3 {
            return None;
        }

        // Look for common verb patterns
        let verbs = [
            "said",
            "stated",
            "introduced",
            "announced",
            "proposed",
            "signed",
            "passed",
            "rejected",
            "approved",
            "denied",
            "confirmed",
            "reported",
            "revealed",
            "showed",
        ];

        for (i, word) in words.iter().enumerate() {
            let lower_word = word.to_lowercase();
            let clean_word = lower_word.trim_matches(|c: char| !c.is_alphabetic());

            if verbs.contains(&clean_word) && i > 0 && i < words.len() - 1 {
                let subject = words[..i].join(" ");
                let predicate = clean_word.to_string();
                let object = words[i + 1..].join(" ");

                return Some((subject, predicate, object.trim_end_matches('.').to_string()));
            }
        }

        None
    }
}

impl Default for MockFactExtractor {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl FactExtractor for MockFactExtractor {
    async fn extract_facts(&self, text: &str) -> CoreResult<Vec<ExtractedFact>> {
        let sentences = Self::split_sentences(text);
        let mut facts = Vec::new();

        for sentence in sentences {
            // Detect hearsay
            let hearsay_indicators = self.detect_hearsay(sentence);
            let is_hearsay = !hearsay_indicators.is_empty();

            // Try to extract SVO
            if let Some((subject, predicate, object)) = self.extract_svo(sentence) {
                let confidence = self.determine_confidence(sentence, hearsay_indicators.len());

                let mut fact = ExtractedFact::new(subject, predicate, object, sentence);
                fact.confidence = confidence;
                fact.hearsay_indicators = hearsay_indicators;
                fact.is_hearsay = is_hearsay;

                facts.push(fact);
            }
        }

        Ok(facts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_extract_simple_fact() {
        let extractor = MockFactExtractor::new();
        let text = "Senator Smith introduced Bill 2024-456.";

        let facts = extractor.extract_facts(text).await.unwrap();

        assert_eq!(facts.len(), 1);
        assert_eq!(facts[0].subject, "Senator Smith");
        assert_eq!(facts[0].predicate, "introduced");
        assert!(facts[0].object.contains("Bill"));
        assert!(!facts[0].is_hearsay);
    }

    #[tokio::test]
    async fn test_detect_hearsay() {
        let extractor = MockFactExtractor::new();
        let text = "Sources say the deal is reportedly done.";

        let facts = extractor.extract_facts(text).await.unwrap();

        // Even if no SVO extracted, we can test hearsay detection
        let indicators = extractor.detect_hearsay(text);
        assert!(!indicators.is_empty());
        assert!(indicators
            .iter()
            .any(|i| i.indicator_type == HearsayType::AnonymousSource));
        assert!(indicators
            .iter()
            .any(|i| i.indicator_type == HearsayType::Reportedly));
    }

    #[tokio::test]
    async fn test_hearsay_fact_flagged() {
        let extractor = MockFactExtractor::new();
        let text = "Sources say the CEO announced the merger.";

        let facts = extractor.extract_facts(text).await.unwrap();

        assert_eq!(facts.len(), 1);
        assert!(facts[0].is_hearsay);
        assert_eq!(facts[0].confidence, FactConfidence::Low);
    }

    #[tokio::test]
    async fn test_multiple_sentences() {
        let extractor = MockFactExtractor::new();
        let text = "The President signed the bill. Congress passed the amendment.";

        let facts = extractor.extract_facts(text).await.unwrap();

        assert_eq!(facts.len(), 2);
    }

    #[tokio::test]
    async fn test_is_hearsay_trait_method() {
        let extractor = MockFactExtractor::new();

        assert!(extractor.is_hearsay("Sources say it's true").await.unwrap());
        assert!(extractor.is_hearsay("He reportedly left").await.unwrap());
        assert!(!extractor
            .is_hearsay("The document states clearly")
            .await
            .unwrap());
    }
}
