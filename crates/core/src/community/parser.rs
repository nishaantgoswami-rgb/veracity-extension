//! Parser for X Community Notes TSV data files.
//!
//! Community Notes data is available as TSV (tab-separated values) files from:
//! https://communitynotes.x.com/guide/en/under-the-hood/download-data
//!
//! The main files are:
//! - notes-00000.tsv: Note content and metadata
//! - ratings-00000.tsv: User ratings on notes
//! - noteStatusHistory-00000.tsv: Status changes over time

use std::io::{BufRead, BufReader, Read};

use anyhow::{Context, Result};
use chrono::{TimeZone, Utc};
use tracing::{debug, warn};

use super::{CommunityNote, NoteStatus};

/// Parser for Community Notes TSV data files.
pub struct NoteParser {
    /// Whether to only include notes with helpful status
    only_helpful: bool,

    /// Minimum helpful ratio to include
    min_helpful_ratio: f32,
}

impl NoteParser {
    /// Create a new parser with default settings.
    pub fn new() -> Self {
        Self {
            only_helpful: false,
            min_helpful_ratio: 0.0,
        }
    }

    /// Only parse notes that are currently rated helpful.
    pub fn only_helpful(mut self) -> Self {
        self.only_helpful = true;
        self
    }

    /// Set minimum helpful ratio filter.
    pub fn min_helpful_ratio(mut self, ratio: f32) -> Self {
        self.min_helpful_ratio = ratio;
        self
    }

    /// Parse notes from a TSV reader.
    ///
    /// Expected format (tab-separated):
    /// noteId, noteAuthorParticipantId, createdAtMillis, tweetId, classification,
    /// believable, harmful, validationDifficulty, misleadingOther, misleadingFactualError,
    /// misleadingManipulatedMedia, misleadingOutdatedInformation, misleadingMissingImportantContext,
    /// misleadingSatire, notMisleadingOther, notMisleadingFactuallyCorrect,
    /// notMisleadingOutdatedButNotWhenWritten, notMisleadingClearlySatire,
    /// notMisleadingPersonalOpinion, trustworthySources, summary, isMediaNote
    pub fn parse_notes<R: Read>(&self, reader: R) -> Result<Vec<CommunityNote>> {
        let buf_reader = BufReader::new(reader);
        let mut notes = Vec::new();
        let mut line_num = 0;

        for line in buf_reader.lines() {
            line_num += 1;
            let line = line.context("Failed to read line")?;

            // Skip header line
            if line_num == 1 && line.starts_with("noteId") {
                continue;
            }

            // Skip empty lines
            if line.trim().is_empty() {
                continue;
            }

            match self.parse_note_line(&line) {
                Ok(Some(note)) => {
                    if self.should_include(&note) {
                        notes.push(note);
                    }
                }
                Ok(None) => {
                    // Line was parsed but didn't contain valid note data
                }
                Err(e) => {
                    warn!(line = line_num, error = %e, "Failed to parse note line");
                }
            }
        }

        debug!(count = notes.len(), "Parsed community notes");
        Ok(notes)
    }

    /// Parse a single note line.
    fn parse_note_line(&self, line: &str) -> Result<Option<CommunityNote>> {
        let fields: Vec<&str> = line.split('\t').collect();

        if fields.len() < 5 {
            return Ok(None);
        }

        let note_id = fields[0].to_string();
        if note_id.is_empty() {
            return Ok(None);
        }

        // Field 3 is tweetId - we'll construct the URL from it
        let tweet_id = fields.get(3).unwrap_or(&"").to_string();
        if tweet_id.is_empty() {
            return Ok(None);
        }

        // Construct Twitter URL from tweet ID
        let target_url = format!("https://x.com/i/status/{}", tweet_id);

        // Field 2 is createdAtMillis
        let created_at = fields
            .get(2)
            .and_then(|s| s.parse::<i64>().ok())
            .and_then(|ms| Utc.timestamp_millis_opt(ms).single())
            .unwrap_or_else(Utc::now);

        // Field 4 is classification
        let classification = fields.get(4).map(|s| s.to_string());

        // Field 21 is summary/note text (the actual note content)
        // TSV columns: noteId(0), noteAuthorParticipantId(1), createdAtMillis(2), tweetId(3),
        // classification(4), believable(5), harmful(6), validationDifficulty(7),
        // misleadingOther(8), misleadingFactualError(9), misleadingManipulatedMedia(10),
        // misleadingOutdatedInformation(11), misleadingMissingImportantContext(12),
        // misleadingUnverifiedClaimAsFact(13), misleadingSatire(14), notMisleadingOther(15),
        // notMisleadingFactuallyCorrect(16), notMisleadingOutdatedButNotWhenWritten(17),
        // notMisleadingClearlySatire(18), notMisleadingPersonalOpinion(19),
        // trustworthySources(20), summary(21), isMediaNote(22), isCollaborativeNote(23)
        let note_text = fields.get(21).unwrap_or(&"").to_string();

        let mut note = CommunityNote::new(note_id, target_url, note_text);
        note.classification = classification;
        note.created_at = created_at;

        Ok(Some(note))
    }

    /// Parse note status history to update note statuses.
    pub fn parse_status_history<R: Read>(
        &self,
        reader: R,
        notes: &mut [CommunityNote],
    ) -> Result<()> {
        let buf_reader = BufReader::new(reader);
        let mut line_num = 0;

        // Build a map of note_id -> note index
        let note_indices: std::collections::HashMap<_, _> = notes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.note_id.clone(), i))
            .collect();

        for line in buf_reader.lines() {
            line_num += 1;
            let line = line.context("Failed to read line")?;

            // Skip header
            if line_num == 1 && line.starts_with("noteId") {
                continue;
            }

            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 3 {
                continue;
            }

            let note_id = fields[0];
            let status_str = fields.get(2).unwrap_or(&"");

            if let Some(&idx) = note_indices.get(note_id) {
                notes[idx].status = NoteStatus::parse(status_str);
            }
        }

        Ok(())
    }

    /// Parse ratings to calculate helpful scores.
    pub fn parse_ratings<R: Read>(&self, reader: R, notes: &mut [CommunityNote]) -> Result<()> {
        let buf_reader = BufReader::new(reader);
        let mut line_num = 0;

        // Build a map of note_id -> (helpful_count, not_helpful_count)
        let mut ratings: std::collections::HashMap<String, (u32, u32)> =
            std::collections::HashMap::new();

        for line in buf_reader.lines() {
            line_num += 1;
            let line = line.context("Failed to read line")?;

            // Skip header
            if line_num == 1 && line.starts_with("noteId") {
                continue;
            }

            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() < 5 {
                continue;
            }

            let note_id = fields[0].to_string();
            // Field 4 is helpfulnessLevel
            let helpfulness = fields.get(4).unwrap_or(&"");

            let entry = ratings.entry(note_id).or_insert((0, 0));
            match *helpfulness {
                "HELPFUL" => entry.0 += 1,
                "NOT_HELPFUL" => entry.1 += 1,
                _ => {}
            }
        }

        // Apply ratings to notes
        for note in notes.iter_mut() {
            if let Some(&(helpful, not_helpful)) = ratings.get(&note.note_id) {
                note.helpful_count = helpful;
                note.not_helpful_count = not_helpful;
                let total = helpful + not_helpful;
                if total > 0 {
                    note.helpful_ratio = helpful as f32 / total as f32;
                }
            }
        }

        Ok(())
    }

    /// Check if a note should be included based on filters.
    fn should_include(&self, note: &CommunityNote) -> bool {
        if self.only_helpful && !note.is_shown() {
            return false;
        }

        if note.helpful_ratio < self.min_helpful_ratio {
            return false;
        }

        true
    }
}

impl Default for NoteParser {
    fn default() -> Self {
        Self::new()
    }
}

/// Parse Community Notes data from multiple files.
///
/// This is the main entry point for loading Community Notes data.
#[allow(dead_code)] // Will be used when implementing data sync feature
pub fn parse_community_notes_data<R1: Read, R2: Read, R3: Read>(
    notes_reader: R1,
    status_reader: Option<R2>,
    ratings_reader: Option<R3>,
) -> Result<Vec<CommunityNote>> {
    let parser = NoteParser::new();

    let mut notes = parser.parse_notes(notes_reader)?;

    if let Some(reader) = status_reader {
        parser.parse_status_history(reader, &mut notes)?;
    }

    if let Some(reader) = ratings_reader {
        parser.parse_ratings(reader, &mut notes)?;
    }

    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_parse_empty() {
        let data = "noteId\ttweetAuthorParticipantId\tcreatedAtMillis\ttweetId\tclassification\n";
        let parser = NoteParser::new();
        let notes = parser.parse_notes(Cursor::new(data)).unwrap();
        assert!(notes.is_empty());
    }

    #[test]
    fn test_parse_note_line() {
        // TSV line with all 24 fields (as of Jan 2026 format)
        // Fields: noteId(0), noteAuthorParticipantId(1), createdAtMillis(2), tweetId(3),
        // classification(4), believable(5), harmful(6), validationDifficulty(7),
        // misleadingOther(8), misleadingFactualError(9), misleadingManipulatedMedia(10),
        // misleadingOutdatedInformation(11), misleadingMissingImportantContext(12),
        // misleadingUnverifiedClaimAsFact(13), misleadingSatire(14), notMisleadingOther(15),
        // notMisleadingFactuallyCorrect(16), notMisleadingOutdatedButNotWhenWritten(17),
        // notMisleadingClearlySatire(18), notMisleadingPersonalOpinion(19),
        // trustworthySources(20), summary(21), isMediaNote(22), isCollaborativeNote(23)
        let line = "note123\tauthor456\t1704067200000\ttweet789\tMISLEADING\t\t\t\t0\t1\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t1\tThis is the note text\t0\t0";
        let parser = NoteParser::new();
        let note = parser.parse_note_line(line).unwrap().unwrap();

        assert_eq!(note.note_id, "note123");
        assert!(note.target_url.contains("tweet789"));
        assert_eq!(note.note_text, "This is the note text");
    }

    #[test]
    fn test_parser_only_helpful_filter() {
        let parser = NoteParser::new().only_helpful();

        let mut note = CommunityNote::new("note1", "https://x.com/status/1", "Test");
        note.status = NoteStatus::NeedsMoreRatings;
        assert!(!parser.should_include(&note));

        note.status = NoteStatus::CurrentlyRatedHelpful;
        assert!(parser.should_include(&note));
    }
}
