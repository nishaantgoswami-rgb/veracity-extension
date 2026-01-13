//! Core types for provenance tracking.

use serde::{Deserialize, Serialize};

/// Credibility ranking for a source.
///
/// Based on the BRD provenance scoring system:
/// - Primary (100%): Direct evidence (documents, court filings, transcripts)
/// - Secondary (80%): News articles citing primary sources
/// - Tertiary (50%): Commentary or analysis
/// - Hearsay (10%): Unverified claims without attribution
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum SourceRank {
    /// Direct evidence: documents, videos, court filings, transcripts, official records
    Primary,
    /// News articles or reports that cite primary sources
    Secondary,
    /// Commentary, analysis, or opinion pieces
    Tertiary,
    /// Unverified claims, anonymous sources, speculation
    #[default]
    Hearsay,
}

impl SourceRank {
    /// Get the credibility score (0-100) for this rank.
    pub fn credibility_score(&self) -> u8 {
        match self {
            Self::Primary => 100,
            Self::Secondary => 80,
            Self::Tertiary => 50,
            Self::Hearsay => 10,
        }
    }

    /// Get a human-readable description.
    pub fn description(&self) -> &'static str {
        match self {
            Self::Primary => "Direct evidence (document, video, official record)",
            Self::Secondary => "News report citing primary sources",
            Self::Tertiary => "Commentary or analysis",
            Self::Hearsay => "Unverified claim or anonymous source",
        }
    }

    /// Check if this source is considered reliable (Primary or Secondary).
    pub fn is_reliable(&self) -> bool {
        matches!(self, Self::Primary | Self::Secondary)
    }
}

/// Type of artifact/evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ArtifactType {
    /// PDF document
    Document,
    /// Video file or stream
    Video,
    /// Audio recording
    Audio,
    /// Court filing (PACER, state registries)
    CourtFiling,
    /// Scientific paper (arxiv, PubMed)
    ScientificPaper,
    /// Government press release or statement
    GovernmentStatement,
    /// Official transcript
    Transcript,
    /// News article
    NewsArticle,
    /// Blog post or opinion piece
    Commentary,
    /// Social media post
    SocialMedia,
    /// Unknown or unclassified
    Unknown,
}

impl ArtifactType {
    /// Get the typical source rank for this artifact type.
    pub fn typical_rank(&self) -> SourceRank {
        match self {
            Self::Document
            | Self::CourtFiling
            | Self::ScientificPaper
            | Self::GovernmentStatement
            | Self::Transcript
            | Self::Video
            | Self::Audio => SourceRank::Primary,

            Self::NewsArticle => SourceRank::Secondary,

            Self::Commentary | Self::SocialMedia => SourceRank::Tertiary,

            Self::Unknown => SourceRank::Hearsay,
        }
    }

    /// Check if this artifact type is typically a primary source.
    pub fn is_primary(&self) -> bool {
        self.typical_rank() == SourceRank::Primary
    }
}

/// Classification result for a source URL.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceClassification {
    /// The determined rank
    pub rank: SourceRank,
    /// The artifact type
    pub artifact_type: ArtifactType,
    /// Confidence in this classification (0.0 to 1.0)
    pub confidence: f32,
    /// Reason for this classification
    pub reason: String,
}

impl SourceClassification {
    /// Create a new classification.
    pub fn new(
        rank: SourceRank,
        artifact_type: ArtifactType,
        confidence: f32,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            rank,
            artifact_type,
            confidence,
            reason: reason.into(),
        }
    }

    /// Create a classification for an unknown source.
    pub fn unknown() -> Self {
        Self {
            rank: SourceRank::Hearsay,
            artifact_type: ArtifactType::Unknown,
            confidence: 0.0,
            reason: "Unable to classify source".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_source_rank_ordering() {
        // Primary is most credible, Hearsay is least
        // Ord derives based on enum variant order, so we test credibility scores instead
        assert!(
            SourceRank::Primary.credibility_score() > SourceRank::Secondary.credibility_score()
        );
        assert!(
            SourceRank::Secondary.credibility_score() > SourceRank::Tertiary.credibility_score()
        );
        assert!(SourceRank::Tertiary.credibility_score() > SourceRank::Hearsay.credibility_score());
    }

    #[test]
    fn test_source_rank_scores() {
        assert_eq!(SourceRank::Primary.credibility_score(), 100);
        assert_eq!(SourceRank::Secondary.credibility_score(), 80);
        assert_eq!(SourceRank::Tertiary.credibility_score(), 50);
        assert_eq!(SourceRank::Hearsay.credibility_score(), 10);
    }

    #[test]
    fn test_source_rank_reliability() {
        assert!(SourceRank::Primary.is_reliable());
        assert!(SourceRank::Secondary.is_reliable());
        assert!(!SourceRank::Tertiary.is_reliable());
        assert!(!SourceRank::Hearsay.is_reliable());
    }

    #[test]
    fn test_artifact_type_typical_rank() {
        assert_eq!(
            ArtifactType::CourtFiling.typical_rank(),
            SourceRank::Primary
        );
        assert_eq!(
            ArtifactType::NewsArticle.typical_rank(),
            SourceRank::Secondary
        );
        assert_eq!(
            ArtifactType::Commentary.typical_rank(),
            SourceRank::Tertiary
        );
    }

    #[test]
    fn test_source_classification() {
        let classification = SourceClassification::new(
            SourceRank::Primary,
            ArtifactType::Document,
            0.95,
            "PDF from .gov domain",
        );

        assert_eq!(classification.rank, SourceRank::Primary);
        assert_eq!(classification.confidence, 0.95);
    }
}
