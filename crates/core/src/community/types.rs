//! Types for Community Notes data.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A Community Note from X (Twitter).
///
/// Community Notes allow people to collaboratively add context to
/// potentially misleading content on X.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommunityNote {
    /// Unique note identifier (from X)
    pub note_id: String,

    /// The URL this note is attached to (normalized)
    pub target_url: String,

    /// The full text of the note
    pub note_text: String,

    /// Current status of the note
    pub status: NoteStatus,

    /// Number of raters who found this helpful
    pub helpful_count: u32,

    /// Number of raters who found this not helpful
    pub not_helpful_count: u32,

    /// Helpfulness ratio (0.0 to 1.0)
    pub helpful_ratio: f32,

    /// Whether the note was rated helpful by users across different viewpoints
    /// This is the key "bridging" metric - notes need agreement from diverse perspectives
    pub is_bridging: bool,

    /// Classification of note type
    pub classification: Option<String>,

    /// When the note was created
    pub created_at: DateTime<Utc>,

    /// When the note was last updated
    pub updated_at: Option<DateTime<Utc>>,

    /// Summary for display (shortened version)
    pub summary: Option<String>,
}

impl CommunityNote {
    /// Create a new community note.
    pub fn new(
        note_id: impl Into<String>,
        target_url: impl Into<String>,
        note_text: impl Into<String>,
    ) -> Self {
        Self {
            note_id: note_id.into(),
            target_url: target_url.into(),
            note_text: note_text.into(),
            status: NoteStatus::NeedsMoreRatings,
            helpful_count: 0,
            not_helpful_count: 0,
            helpful_ratio: 0.0,
            is_bridging: false,
            classification: None,
            created_at: Utc::now(),
            updated_at: None,
            summary: None,
        }
    }

    /// Check if the note is currently shown (helpful status).
    pub fn is_shown(&self) -> bool {
        matches!(self.status, NoteStatus::CurrentlyRatedHelpful)
    }

    /// Get a display-friendly summary.
    pub fn display_summary(&self) -> &str {
        self.summary.as_deref().unwrap_or_else(|| {
            // Return first 200 chars of note text as fallback
            if self.note_text.len() > 200 {
                &self.note_text[..200]
            } else {
                &self.note_text
            }
        })
    }

    /// Format the helpfulness as a human-readable string.
    pub fn helpfulness_display(&self) -> String {
        let total = self.helpful_count + self.not_helpful_count;
        if total == 0 {
            "No ratings yet".to_string()
        } else {
            format!(
                "{} found helpful ({}%)",
                self.helpful_count,
                (self.helpful_ratio * 100.0) as u32
            )
        }
    }
}

/// Status of a Community Note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteStatus {
    /// Note needs more ratings before a status is determined
    NeedsMoreRatings,

    /// Note is currently rated helpful and shown to users
    CurrentlyRatedHelpful,

    /// Note was previously rated helpful but status changed
    CurrentlyRatedNotHelpful,

    /// Note is under review
    UnderReview,
}

impl NoteStatus {
    /// Parse from X Community Notes status string.
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "currently_rated_helpful" | "currentlyratedhelpful" => Self::CurrentlyRatedHelpful,
            "currently_rated_not_helpful" | "currentlyratednoThelpful" => {
                Self::CurrentlyRatedNotHelpful
            }
            "needs_more_ratings" | "needsmoreratings" => Self::NeedsMoreRatings,
            _ => Self::UnderReview,
        }
    }

    /// Get display label.
    pub fn display_label(&self) -> &'static str {
        match self {
            Self::NeedsMoreRatings => "Needs More Ratings",
            Self::CurrentlyRatedHelpful => "Rated Helpful",
            Self::CurrentlyRatedNotHelpful => "Not Rated Helpful",
            Self::UnderReview => "Under Review",
        }
    }
}

/// A rating on a Community Note.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteRating {
    /// The note being rated
    pub note_id: String,

    /// Whether the rater found it helpful
    pub helpful: bool,

    /// Tags explaining why (optional)
    pub tags: Vec<String>,

    /// When the rating was submitted
    pub rated_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_note_creation() {
        let note = CommunityNote::new(
            "note123",
            "https://example.com/article",
            "This article contains misleading information about...",
        );

        assert_eq!(note.note_id, "note123");
        assert!(!note.is_shown());
        assert_eq!(note.status, NoteStatus::NeedsMoreRatings);
    }

    #[test]
    fn test_note_shown_status() {
        let mut note = CommunityNote::new("note123", "https://example.com", "Test note");
        assert!(!note.is_shown());

        note.status = NoteStatus::CurrentlyRatedHelpful;
        assert!(note.is_shown());
    }

    #[test]
    fn test_status_parsing() {
        assert_eq!(
            NoteStatus::parse("currently_rated_helpful"),
            NoteStatus::CurrentlyRatedHelpful
        );
        assert_eq!(
            NoteStatus::parse("NEEDS_MORE_RATINGS"),
            NoteStatus::NeedsMoreRatings
        );
        assert_eq!(NoteStatus::parse("unknown"), NoteStatus::UnderReview);
    }

    #[test]
    fn test_helpfulness_display() {
        let mut note = CommunityNote::new("note123", "https://example.com", "Test");
        assert_eq!(note.helpfulness_display(), "No ratings yet");

        note.helpful_count = 80;
        note.not_helpful_count = 20;
        note.helpful_ratio = 0.8;
        assert_eq!(note.helpfulness_display(), "80 found helpful (80%)");
    }
}
