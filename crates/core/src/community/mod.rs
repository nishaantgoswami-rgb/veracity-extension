//! # Community Notes Module
//!
//! Integration with X (Twitter) Community Notes for crowdsourced fact-checking.
//!
//! Community Notes is an open-source system that allows users to add context
//! to potentially misleading content. The data is publicly available and can
//! be downloaded from: https://communitynotes.x.com/guide/en/under-the-hood/download-data
//!
//! ## Features
//! - Parse Community Notes TSV data files
//! - Match URLs against the notes database
//! - URL normalization for fuzzy matching
//! - Display helpful scores and contributor ratings

mod matcher;
mod parser;
mod types;

pub use matcher::{normalize_url, MatchResult, NoteMatcher};
pub use parser::NoteParser;
pub use types::{CommunityNote, NoteRating, NoteStatus};
