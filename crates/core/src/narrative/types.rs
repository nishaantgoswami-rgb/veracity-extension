//! Types for narrative clustering.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// An article with its embedding vector.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArticleEmbedding {
    /// Unique article identifier
    pub article_id: String,
    /// Article title
    pub title: String,
    /// Article source/publication
    pub source: Option<String>,
    /// When the article was published
    pub published_at: Option<DateTime<Utc>>,
    /// The embedding vector
    pub embedding: Vec<f32>,
    /// Optional cluster assignment
    pub cluster_id: Option<usize>,
}

impl ArticleEmbedding {
    /// Create a new article embedding.
    pub fn new(
        article_id: impl Into<String>,
        title: impl Into<String>,
        embedding: Vec<f32>,
    ) -> Self {
        Self {
            article_id: article_id.into(),
            title: title.into(),
            source: None,
            published_at: None,
            embedding,
            cluster_id: None,
        }
    }

    /// Set the source.
    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.source = Some(source.into());
        self
    }

    /// Set the published date.
    pub fn with_published_at(mut self, published_at: DateTime<Utc>) -> Self {
        self.published_at = Some(published_at);
        self
    }

    /// Get embedding dimension.
    pub fn dimension(&self) -> usize {
        self.embedding.len()
    }
}

/// A cluster of articles representing a narrative.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NarrativeCluster {
    /// Cluster identifier (0-indexed)
    pub id: usize,
    /// Human-readable label for the narrative
    pub label: String,
    /// Optional detailed description
    pub description: Option<String>,
    /// IDs of articles in this cluster
    pub article_ids: Vec<String>,
    /// Representative article titles (for display)
    pub representative_titles: Vec<String>,
    /// Centroid of the cluster
    pub centroid: Vec<f32>,
    /// Percentage of total articles in this cluster
    pub percentage: f32,
}

impl NarrativeCluster {
    /// Create a new narrative cluster.
    pub fn new(id: usize, article_ids: Vec<String>, centroid: Vec<f32>) -> Self {
        Self {
            id,
            label: format!("Narrative {}", id + 1),
            description: None,
            article_ids,
            representative_titles: Vec::new(),
            centroid,
            percentage: 0.0,
        }
    }

    /// Set the label.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }

    /// Set the description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Number of articles in this cluster.
    pub fn size(&self) -> usize {
        self.article_ids.len()
    }
}

/// Result of clustering operation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterResult {
    /// The narrative clusters
    pub clusters: Vec<NarrativeCluster>,
    /// Number of articles clustered
    pub total_articles: usize,
    /// Number of clusters found
    pub num_clusters: usize,
    /// Inertia (within-cluster sum of squares) - lower is better
    pub inertia: f32,
}

impl ClusterResult {
    /// Create a new cluster result.
    pub fn new(clusters: Vec<NarrativeCluster>, total_articles: usize, inertia: f32) -> Self {
        let num_clusters = clusters.len();
        Self {
            clusters,
            total_articles,
            num_clusters,
            inertia,
        }
    }

    /// Get a cluster by ID.
    pub fn get_cluster(&self, id: usize) -> Option<&NarrativeCluster> {
        self.clusters.iter().find(|c| c.id == id)
    }

    /// Find which cluster an article belongs to.
    pub fn find_article_cluster(&self, article_id: &str) -> Option<&NarrativeCluster> {
        self.clusters
            .iter()
            .find(|c| c.article_ids.contains(&article_id.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_article_embedding_creation() {
        let embedding = ArticleEmbedding::new("art1", "Test Article", vec![0.1, 0.2, 0.3]);
        assert_eq!(embedding.article_id, "art1");
        assert_eq!(embedding.dimension(), 3);
    }

    #[test]
    fn test_narrative_cluster_creation() {
        let cluster = NarrativeCluster::new(
            0,
            vec!["art1".to_string(), "art2".to_string()],
            vec![0.5, 0.5],
        );
        assert_eq!(cluster.size(), 2);
        assert_eq!(cluster.label, "Narrative 1");
    }
}
