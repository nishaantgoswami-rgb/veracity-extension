//! Port definitions (traits) for the analysis module.
//!
//! These traits define the interfaces for the "Truth Engine" components.
//! Future implementations will use local LLMs via `ollama-rs`.

use async_trait::async_trait;

use super::types::{DefluffedContent, ExtractedFact};
use crate::CoreResult;

/// Port for stripping emotional language and detecting logical fallacies.
///
/// The DeFluffer is responsible for:
/// - Identifying emotionally charged language
/// - Detecting logical fallacies
/// - Producing cleaned, neutral text
/// - Scoring emotional intensity
///
/// # Example
///
/// ```ignore
/// let defluffer = OllamaDeFluffer::new();
/// let result = defluffer.defluff(article_text).await?;
/// println!("Cleaned: {}", result.cleaned);
/// println!("Found {} fallacies", result.fallacies.len());
/// ```
#[async_trait]
pub trait DeFluffer: Send + Sync {
    /// Analyze text and remove emotional language/fallacies.
    ///
    /// # Arguments
    /// * `text` - The raw article text to analyze
    ///
    /// # Returns
    /// Analysis result with cleaned text and detected issues.
    async fn defluff(&self, text: &str) -> CoreResult<DefluffedContent>;

    /// Quick check if text contains significant emotional language.
    ///
    /// This is a faster, less thorough check suitable for filtering.
    ///
    /// # Arguments
    /// * `text` - The text to check
    ///
    /// # Returns
    /// Estimated emotional score (0.0 = neutral, 1.0 = highly emotional)
    async fn quick_emotional_score(&self, text: &str) -> CoreResult<f32> {
        // Default implementation does full analysis
        let result = self.defluff(text).await?;
        Ok(result.emotional_score)
    }
}

/// Port for extracting factual assertions from text.
///
/// The FactExtractor is responsible for:
/// - Parsing sentences into subject-verb-object assertions
/// - Identifying hearsay indicators ("reportedly", "sources say")
/// - Scoring confidence based on attribution quality
/// - Flagging unverified claims
///
/// # Example
///
/// ```ignore
/// let extractor = OllamaFactExtractor::new();
/// let facts = extractor.extract_facts(article_text).await?;
/// for fact in facts {
///     if fact.is_hearsay {
///         println!("UNVERIFIED: {}", fact.as_statement());
///     } else {
///         println!("FACT: {}", fact.as_statement());
///     }
/// }
/// ```
#[async_trait]
pub trait FactExtractor: Send + Sync {
    /// Extract factual assertions from text.
    ///
    /// # Arguments
    /// * `text` - The article text to analyze
    ///
    /// # Returns
    /// Vector of extracted facts with confidence scores and hearsay flags.
    async fn extract_facts(&self, text: &str) -> CoreResult<Vec<ExtractedFact>>;

    /// Check if a specific sentence contains hearsay indicators.
    ///
    /// # Arguments
    /// * `sentence` - A single sentence to check
    ///
    /// # Returns
    /// `true` if hearsay indicators are present.
    async fn is_hearsay(&self, sentence: &str) -> CoreResult<bool> {
        // Default: check common hearsay phrases
        let hearsay_phrases = [
            "sources say",
            "sources familiar with",
            "reportedly",
            "allegedly",
            "according to sources",
            "anonymous sources",
            "it is believed",
            "some say",
            "many believe",
        ];

        let lower = sentence.to_lowercase();
        Ok(hearsay_phrases.iter().any(|phrase| lower.contains(phrase)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::types::{FactConfidence, PhraseCategory, RemovedPhrase};

    // Mock implementation for testing
    struct TestDeFluffer;

    #[async_trait]
    impl DeFluffer for TestDeFluffer {
        async fn defluff(&self, text: &str) -> CoreResult<DefluffedContent> {
            Ok(DefluffedContent {
                original: text.to_string(),
                cleaned: text.to_string(),
                removed_phrases: vec![],
                fallacies: vec![],
                emotional_score: 0.0,
                provenance_score: 50,
            })
        }
    }

    struct TestFactExtractor;

    #[async_trait]
    impl FactExtractor for TestFactExtractor {
        async fn extract_facts(&self, _text: &str) -> CoreResult<Vec<ExtractedFact>> {
            Ok(vec![])
        }
    }

    #[tokio::test]
    async fn test_default_is_hearsay() {
        let extractor = TestFactExtractor;

        assert!(extractor
            .is_hearsay("Sources say the deal is done")
            .await
            .unwrap());
        assert!(extractor
            .is_hearsay("He reportedly left the building")
            .await
            .unwrap());
        assert!(extractor
            .is_hearsay("According to anonymous sources")
            .await
            .unwrap());
        assert!(!extractor
            .is_hearsay("The document states clearly")
            .await
            .unwrap());
    }
}
