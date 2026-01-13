//! # Provenance Module
//!
//! Logic for tracking source chains and credibility scoring.
//!
//! ## Core Concepts
//!
//! - **Evidence Chain**: The path from a claim back to its primary source
//! - **Source Rank**: Credibility classification (Primary, Secondary, Hearsay)
//! - **Artifact Type**: Classification of source material (document, video, etc.)
//! - **Primary Source Hunter**: Traces claims to their origins

mod evidence_chain;
mod hunter;
mod types;

pub use evidence_chain::{ChainSummary, EvidenceChain, EvidenceNode};
pub use hunter::{HunterConfig, PrimarySourceHunter, SourceClassifier, UrlClassifier};
pub use types::{ArtifactType, SourceClassification, SourceRank};
