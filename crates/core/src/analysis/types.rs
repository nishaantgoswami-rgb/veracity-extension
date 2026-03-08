//! Data types for the analysis module.

use serde::{Deserialize, Serialize};

/// Result of de-fluffing an article.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefluffedContent {
    /// Original text that was analyzed
    pub original: String,
    /// Cleaned text with emotional language removed
    pub cleaned: String,
    /// List of removed/flagged phrases
    pub removed_phrases: Vec<RemovedPhrase>,
    /// Detected logical fallacies
    pub fallacies: Vec<DetectedFallacy>,
    /// Overall emotional intensity score (0.0 = neutral, 1.0 = highly emotional)
    pub emotional_score: f32,
    /// Provenance score (0-100) based on source attribution quality
    pub provenance_score: u8,
}

/// A phrase that was removed or flagged during de-fluffing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemovedPhrase {
    /// The original phrase
    pub phrase: String,
    /// Why it was flagged
    pub reason: String,
    /// Category of the phrase
    pub category: PhraseCategory,
    /// Position in original text (character offset)
    pub position: usize,
}

/// Categories of flagged phrases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PhraseCategory {
    /// Emotionally charged adjectives ("controversial", "shocking")
    EmotionalAdjective,
    /// Loaded adverbs ("supposedly", "reportedly", "allegedly")
    LoadedAdverb,
    /// Weasel words ("some say", "many believe")
    WeaselWord,
    /// Appeal to emotion
    AppealToEmotion,
    /// Unattributed claim
    UnattributedClaim,
}

/// A detected logical fallacy in the text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedFallacy {
    /// Type of fallacy
    pub fallacy_type: FallacyType,
    /// The text segment containing the fallacy
    pub text: String,
    /// Explanation of why this is a fallacy
    pub explanation: String,
    /// Confidence in the detection (0.0 to 1.0)
    pub confidence: f32,
}

/// Types of logical fallacies that can be detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FallacyType {
    /// Attack on character rather than argument
    AdHominem,
    /// Misrepresenting someone's argument
    StrawMan,
    /// Citing authority without evidence
    AppealToAuthority,
    /// Assuming what you're trying to prove
    BeggingTheQuestion,
    /// Presenting only two options when more exist
    FalseDichotomy,
    /// Assuming one event caused another without evidence
    FalseCause,
    /// "Everyone believes X, so X must be true"
    Bandwagon,
    /// Attacking a weakened version of the argument
    WeakAnalogy,
    /// Using emotional appeal instead of logic
    AppealToEmotion,
    /// Circular reasoning
    CircularReasoning,
}

impl FallacyType {
    /// Get a human-readable description of this fallacy type.
    pub fn description(&self) -> &'static str {
        match self {
            Self::AdHominem => "Attacking the person rather than their argument",
            Self::StrawMan => "Misrepresenting an argument to make it easier to attack",
            Self::AppealToAuthority => "Citing authority figures without supporting evidence",
            Self::BeggingTheQuestion => "Assuming the conclusion in the premise",
            Self::FalseDichotomy => "Presenting only two options when more exist",
            Self::FalseCause => "Assuming causation from correlation",
            Self::Bandwagon => "Arguing something is true because many believe it",
            Self::WeakAnalogy => "Drawing conclusions from a flawed comparison",
            Self::AppealToEmotion => "Using emotional manipulation instead of logic",
            Self::CircularReasoning => "Using the conclusion as a premise",
        }
    }
}

/// An extracted factual assertion (subject-verb-object).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedFact {
    /// The subject of the assertion (e.g., "Senator Smith")
    pub subject: String,
    /// The predicate/action (e.g., "introduced")
    pub predicate: String,
    /// The object (e.g., "Bill 2024-456")
    pub object: String,
    /// Original sentence this was extracted from
    pub source_sentence: String,
    /// Confidence level in this extraction
    pub confidence: FactConfidence,
    /// Hearsay indicators found
    pub hearsay_indicators: Vec<HearsayIndicator>,
    /// Whether this fact is considered hearsay (unverified)
    pub is_hearsay: bool,
    /// URL of the primary source if available
    pub primary_source_url: Option<String>,
}

impl ExtractedFact {
    /// Create a new extracted fact.
    pub fn new(
        subject: impl Into<String>,
        predicate: impl Into<String>,
        object: impl Into<String>,
        source_sentence: impl Into<String>,
    ) -> Self {
        Self {
            subject: subject.into(),
            predicate: predicate.into(),
            object: object.into(),
            source_sentence: source_sentence.into(),
            confidence: FactConfidence::Medium,
            hearsay_indicators: Vec::new(),
            is_hearsay: false,
            primary_source_url: None,
        }
    }

    /// Format as a simple statement.
    pub fn as_statement(&self) -> String {
        format!("{} {} {}", self.subject, self.predicate, self.object)
    }
}

/// Confidence level for extracted facts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FactConfidence {
    /// Direct quote from primary source (100%)
    VeryHigh,
    /// Direct quote from named, identified source (80%)
    High,
    /// Unnamed but attributed source (50%)
    Medium,
    /// Speculation or opinion framed as fact (10%)
    Low,
}

impl FactConfidence {
    /// Get the numeric score for this confidence level.
    pub fn score(&self) -> u8 {
        match self {
            Self::VeryHigh => 100,
            Self::High => 80,
            Self::Medium => 50,
            Self::Low => 10,
        }
    }
}

impl From<u8> for FactConfidence {
    fn from(score: u8) -> Self {
        match score {
            90..=100 => Self::VeryHigh,
            70..=89 => Self::High,
            40..=69 => Self::Medium,
            _ => Self::Low,
        }
    }
}

/// Indicators of hearsay/unverified claims.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HearsayIndicator {
    /// The indicator phrase (e.g., "sources say")
    pub phrase: String,
    /// Type of hearsay indicator
    pub indicator_type: HearsayType,
}

/// Types of hearsay indicators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HearsayType {
    /// "Anonymous sources", "sources familiar with"
    AnonymousSource,
    /// "Reportedly", "allegedly"
    Reportedly,
    /// "Some say", "many believe"
    WeaselPhrase,
    /// "According to sources"
    UnnamedOfficial,
    /// "It is believed that"
    PassiveVoiceHedge,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extracted_fact_as_statement() {
        let fact = ExtractedFact::new(
            "Senator Smith",
            "introduced",
            "Bill 2024-456",
            "Senator Smith introduced Bill 2024-456 yesterday.",
        );

        assert_eq!(
            fact.as_statement(),
            "Senator Smith introduced Bill 2024-456"
        );
    }

    #[test]
    fn test_fact_confidence_scores() {
        assert_eq!(FactConfidence::VeryHigh.score(), 100);
        assert_eq!(FactConfidence::High.score(), 80);
        assert_eq!(FactConfidence::Medium.score(), 50);
        assert_eq!(FactConfidence::Low.score(), 10);
    }

    #[test]
    fn test_fallacy_descriptions() {
        assert!(!FallacyType::AdHominem.description().is_empty());
        assert!(!FallacyType::StrawMan.description().is_empty());
    }

    #[test]
    fn test_fact_confidence_from_u8() {
        assert_eq!(FactConfidence::from(100), FactConfidence::VeryHigh);
        assert_eq!(FactConfidence::from(90), FactConfidence::VeryHigh);
        assert_eq!(FactConfidence::from(85), FactConfidence::High);
        assert_eq!(FactConfidence::from(70), FactConfidence::High);
        assert_eq!(FactConfidence::from(65), FactConfidence::Medium);
        assert_eq!(FactConfidence::from(40), FactConfidence::Medium);
        assert_eq!(FactConfidence::from(39), FactConfidence::Low);
        assert_eq!(FactConfidence::from(10), FactConfidence::Low);
    }
}
