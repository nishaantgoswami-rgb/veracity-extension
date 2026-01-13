//! Evidence chain tracking for provenance.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use url::Url;
use uuid::Uuid;

use super::types::{ArtifactType, SourceRank};

/// A single node in an evidence chain.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceNode {
    /// Unique identifier for this node
    pub id: Uuid,
    /// URL of this source
    pub url: Url,
    /// Title or description
    pub title: String,
    /// Source rank
    pub rank: SourceRank,
    /// Artifact type
    pub artifact_type: ArtifactType,
    /// Depth in the chain (0 = original article, 1 = first cited source, etc.)
    pub depth: u8,
    /// When this node was discovered
    pub discovered_at: DateTime<Utc>,
}

impl EvidenceNode {
    /// Create a new evidence node.
    pub fn new(
        url: Url,
        title: impl Into<String>,
        rank: SourceRank,
        artifact_type: ArtifactType,
        depth: u8,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            url,
            title: title.into(),
            rank,
            artifact_type,
            depth,
            discovered_at: Utc::now(),
        }
    }

    /// Check if this is a primary source.
    pub fn is_primary(&self) -> bool {
        self.rank == SourceRank::Primary
    }
}

/// A chain of evidence from a claim to its sources.
///
/// The chain represents the path: News Article → Secondary Source → Primary Source
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvidenceChain {
    /// Unique identifier for this chain
    pub id: Uuid,
    /// The claim or assertion this chain supports
    pub claim: String,
    /// Nodes in the chain, ordered by depth (0 = root article)
    pub nodes: Vec<EvidenceNode>,
    /// Overall credibility score (weighted average)
    pub credibility_score: u8,
    /// Whether a primary source was found
    pub has_primary_source: bool,
    /// Maximum depth reached during traversal
    pub max_depth: u8,
    /// When this chain was built
    pub created_at: DateTime<Utc>,
}

impl EvidenceChain {
    /// Create a new empty evidence chain for a claim.
    pub fn new(claim: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            claim: claim.into(),
            nodes: Vec::new(),
            credibility_score: 0,
            has_primary_source: false,
            max_depth: 0,
            created_at: Utc::now(),
        }
    }

    /// Add a node to the chain.
    pub fn add_node(&mut self, node: EvidenceNode) {
        if node.is_primary() {
            self.has_primary_source = true;
        }
        if node.depth > self.max_depth {
            self.max_depth = node.depth;
        }
        self.nodes.push(node);
        self.recalculate_credibility();
    }

    /// Get the root node (original article).
    pub fn root(&self) -> Option<&EvidenceNode> {
        self.nodes.iter().find(|n| n.depth == 0)
    }

    /// Get all primary sources in the chain.
    pub fn primary_sources(&self) -> Vec<&EvidenceNode> {
        self.nodes.iter().filter(|n| n.is_primary()).collect()
    }

    /// Get nodes at a specific depth.
    pub fn nodes_at_depth(&self, depth: u8) -> Vec<&EvidenceNode> {
        self.nodes.iter().filter(|n| n.depth == depth).collect()
    }

    /// Recalculate the overall credibility score.
    fn recalculate_credibility(&mut self) {
        if self.nodes.is_empty() {
            self.credibility_score = 0;
            return;
        }

        // Weight primary sources more heavily
        let mut total_weight = 0u32;
        let mut weighted_sum = 0u32;

        for node in &self.nodes {
            let weight = match node.rank {
                SourceRank::Primary => 4,
                SourceRank::Secondary => 2,
                SourceRank::Tertiary => 1,
                SourceRank::Hearsay => 1,
            };
            total_weight += weight;
            weighted_sum += weight * node.rank.credibility_score() as u32;
        }

        self.credibility_score = if total_weight > 0 {
            (weighted_sum / total_weight) as u8
        } else {
            0
        };
    }

    /// Check if the chain is verified (has at least one primary source).
    pub fn is_verified(&self) -> bool {
        self.has_primary_source
    }

    /// Get a summary of the chain for display.
    pub fn summary(&self) -> ChainSummary {
        ChainSummary {
            claim: self.claim.clone(),
            total_sources: self.nodes.len(),
            primary_sources: self.primary_sources().len(),
            max_depth: self.max_depth,
            credibility_score: self.credibility_score,
            is_verified: self.is_verified(),
        }
    }
}

/// Summary of an evidence chain for display.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainSummary {
    /// The claim being traced
    pub claim: String,
    /// Total number of sources found
    pub total_sources: usize,
    /// Number of primary sources
    pub primary_sources: usize,
    /// Maximum depth traversed
    pub max_depth: u8,
    /// Overall credibility score
    pub credibility_score: u8,
    /// Whether a primary source was found
    pub is_verified: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node(depth: u8, rank: SourceRank) -> EvidenceNode {
        EvidenceNode::new(
            Url::parse("https://example.com").unwrap(),
            format!("Source at depth {}", depth),
            rank,
            ArtifactType::NewsArticle,
            depth,
        )
    }

    #[test]
    fn test_empty_chain() {
        let chain = EvidenceChain::new("Test claim");

        assert_eq!(chain.credibility_score, 0);
        assert!(!chain.has_primary_source);
        assert!(chain.nodes.is_empty());
    }

    #[test]
    fn test_add_nodes() {
        let mut chain = EvidenceChain::new("EPA budget claim");

        chain.add_node(make_node(0, SourceRank::Secondary));
        chain.add_node(make_node(1, SourceRank::Primary));

        assert_eq!(chain.nodes.len(), 2);
        assert!(chain.has_primary_source);
        assert_eq!(chain.max_depth, 1);
    }

    #[test]
    fn test_credibility_calculation() {
        let mut chain = EvidenceChain::new("Test claim");

        // Just hearsay = low score
        chain.add_node(make_node(0, SourceRank::Hearsay));
        assert_eq!(chain.credibility_score, 10);

        // Add primary = higher score
        chain.add_node(make_node(1, SourceRank::Primary));
        assert!(chain.credibility_score > 50);
    }

    #[test]
    fn test_primary_sources_filter() {
        let mut chain = EvidenceChain::new("Test claim");

        chain.add_node(make_node(0, SourceRank::Secondary));
        chain.add_node(make_node(1, SourceRank::Tertiary));
        chain.add_node(make_node(2, SourceRank::Primary));
        chain.add_node(make_node(2, SourceRank::Primary));

        assert_eq!(chain.primary_sources().len(), 2);
    }

    #[test]
    fn test_chain_summary() {
        let mut chain = EvidenceChain::new("Budget reduction claim");
        chain.add_node(make_node(0, SourceRank::Secondary));
        chain.add_node(make_node(1, SourceRank::Primary));

        let summary = chain.summary();

        assert_eq!(summary.total_sources, 2);
        assert_eq!(summary.primary_sources, 1);
        assert!(summary.is_verified);
    }
}
