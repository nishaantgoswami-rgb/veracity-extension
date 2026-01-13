//! # Provenance Module
//!
//! Logic for tracking source chains and credibility scoring.
//!
//! ## Core Concepts
//!
//! - **Evidence Chain**: The path from a claim back to its primary source
//! - **Source Rank**: Credibility classification (Primary, Secondary, Hearsay)
//! - **Artifact Type**: Classification of source material (document, video, etc.)

mod evidence_chain;
mod types;

pub use evidence_chain::{EvidenceChain, EvidenceNode};
pub use types::{ArtifactType, SourceClassification, SourceRank};
