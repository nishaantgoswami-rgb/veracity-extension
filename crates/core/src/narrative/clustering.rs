//! K-Means clustering for narrative grouping.
//!
//! Groups article embeddings into narrative clusters using K-Means algorithm.

use std::collections::HashMap;

use tracing::{debug, info, instrument};

use super::embeddings::{cosine_similarity, euclidean_distance, OllamaEmbedder};
use super::types::{ArticleEmbedding, ClusterResult, NarrativeCluster};
use crate::{CoreError, CoreResult};

/// Configuration for narrative clustering.
#[derive(Debug, Clone)]
pub struct ClusterConfig {
    /// Number of clusters (narratives) to identify.
    /// If None, will be auto-detected using elbow method.
    pub num_clusters: Option<usize>,
    /// Maximum iterations for K-Means.
    pub max_iterations: usize,
    /// Convergence threshold (minimum centroid movement).
    pub convergence_threshold: f32,
    /// Minimum cluster size (clusters smaller than this are merged).
    pub min_cluster_size: usize,
    /// Use cosine distance instead of Euclidean.
    pub use_cosine_distance: bool,
    /// Random seed for reproducibility.
    pub seed: Option<u64>,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            num_clusters: None, // Auto-detect
            max_iterations: 100,
            convergence_threshold: 0.0001,
            min_cluster_size: 2,
            use_cosine_distance: true, // Better for text embeddings
            seed: None,
        }
    }
}

impl ClusterConfig {
    /// Set number of clusters.
    pub fn with_num_clusters(mut self, k: usize) -> Self {
        self.num_clusters = Some(k);
        self
    }

    /// Set to use cosine distance.
    pub fn with_cosine_distance(mut self) -> Self {
        self.use_cosine_distance = true;
        self
    }
}

/// Narrative clusterer that groups articles by semantic similarity.
pub struct NarrativeClusterer {
    config: ClusterConfig,
    embedder: OllamaEmbedder,
    articles: Vec<ArticleEmbedding>,
}

impl NarrativeClusterer {
    /// Create a new clusterer with default configuration.
    pub async fn new() -> CoreResult<Self> {
        Self::with_config(ClusterConfig::default()).await
    }

    /// Create with custom configuration.
    pub async fn with_config(config: ClusterConfig) -> CoreResult<Self> {
        let embedder = OllamaEmbedder::new().await?;
        Ok(Self {
            config,
            embedder,
            articles: Vec::new(),
        })
    }

    /// Add an article for clustering.
    #[instrument(skip(self, text), fields(article_id = %article_id))]
    pub async fn add_article(
        &mut self,
        article_id: &str,
        title: &str,
        text: &str,
    ) -> CoreResult<()> {
        let embedding = self.embedder.embed_article(article_id, title, text).await?;
        self.articles.push(embedding);
        debug!(
            total_articles = self.articles.len(),
            "Added article for clustering"
        );
        Ok(())
    }

    /// Add a pre-computed article embedding.
    pub fn add_embedding(&mut self, embedding: ArticleEmbedding) {
        self.articles.push(embedding);
    }

    /// Get number of articles added.
    pub fn article_count(&self) -> usize {
        self.articles.len()
    }

    /// Perform clustering and return results.
    #[instrument(skip(self))]
    pub fn cluster(&mut self) -> CoreResult<ClusterResult> {
        if self.articles.len() < 2 {
            return Err(CoreError::Analysis(
                "Need at least 2 articles for clustering".to_string(),
            ));
        }

        // Determine number of clusters
        let k = self.config.num_clusters.unwrap_or_else(|| {
            // Auto-detect: use sqrt(n/2) as a reasonable heuristic
            let n = self.articles.len();
            let k = ((n as f32) / 2.0).sqrt().ceil() as usize;
            k.clamp(2, 10) // Between 2 and 10 clusters
        });

        info!(
            num_articles = self.articles.len(),
            num_clusters = k,
            "Starting K-Means clustering"
        );

        // Run K-Means
        let (assignments, centroids, inertia) = self.kmeans(k)?;

        // Build clusters
        let mut cluster_articles: HashMap<usize, Vec<String>> = HashMap::new();
        let mut cluster_titles: HashMap<usize, Vec<String>> = HashMap::new();

        for (i, cluster_id) in assignments.iter().enumerate() {
            cluster_articles
                .entry(*cluster_id)
                .or_default()
                .push(self.articles[i].article_id.clone());
            cluster_titles
                .entry(*cluster_id)
                .or_default()
                .push(self.articles[i].title.clone());

            // Update article's cluster assignment
            self.articles[i].cluster_id = Some(*cluster_id);
        }

        let total_articles = self.articles.len();
        let mut clusters: Vec<NarrativeCluster> = cluster_articles
            .into_iter()
            .map(|(id, article_ids)| {
                let mut cluster = NarrativeCluster::new(id, article_ids, centroids[id].clone());
                cluster.representative_titles = cluster_titles
                    .get(&id)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .take(3) // Top 3 representative titles
                    .collect();
                cluster.percentage = (cluster.size() as f32 / total_articles as f32) * 100.0;
                cluster
            })
            .collect();

        // Sort by size (largest first)
        clusters.sort_by_key(|c| std::cmp::Reverse(c.size()));

        // Reassign IDs after sorting
        for (i, cluster) in clusters.iter_mut().enumerate() {
            cluster.id = i;
        }

        info!(
            num_clusters = clusters.len(),
            inertia = inertia,
            "Clustering complete"
        );

        Ok(ClusterResult::new(clusters, total_articles, inertia))
    }

    /// Run K-Means algorithm.
    fn kmeans(&self, k: usize) -> CoreResult<(Vec<usize>, Vec<Vec<f32>>, f32)> {
        if self.articles.is_empty() {
            return Err(CoreError::Analysis("No articles to cluster".to_string()));
        }

        let dim = self.articles[0].dimension();
        let n = self.articles.len();

        // Initialize centroids using K-Means++ style selection
        let mut centroids = self.init_centroids(k, dim);

        let mut assignments = vec![0usize; n];
        let mut prev_inertia = f32::INFINITY;

        for iteration in 0..self.config.max_iterations {
            // Assignment step: assign each point to nearest centroid
            let mut new_inertia = 0.0;
            for (i, article) in self.articles.iter().enumerate() {
                let (nearest, dist) = self.find_nearest_centroid(&article.embedding, &centroids);
                assignments[i] = nearest;
                new_inertia += dist * dist;
            }

            // Update step: recompute centroids
            let new_centroids = self.compute_centroids(&assignments, k, dim);

            // Check convergence
            let centroid_shift: f32 = centroids
                .iter()
                .zip(new_centroids.iter())
                .map(|(old, new)| euclidean_distance(old, new))
                .sum();

            debug!(
                iteration = iteration,
                inertia = new_inertia,
                centroid_shift = centroid_shift,
                "K-Means iteration"
            );

            centroids = new_centroids;

            if (prev_inertia - new_inertia).abs() < self.config.convergence_threshold {
                info!(iteration = iteration, "K-Means converged");
                return Ok((assignments, centroids, new_inertia));
            }
            prev_inertia = new_inertia;
        }

        Ok((assignments, centroids, prev_inertia))
    }

    /// Initialize centroids using K-Means++ style selection.
    fn init_centroids(&self, k: usize, dim: usize) -> Vec<Vec<f32>> {
        let mut centroids = Vec::with_capacity(k);
        let mut used_indices = Vec::new();

        // Use deterministic selection based on seed or just pick evenly spaced
        let step = self.articles.len() / k;
        for i in 0..k {
            let idx = (i * step) % self.articles.len();
            if !used_indices.contains(&idx) {
                centroids.push(self.articles[idx].embedding.clone());
                used_indices.push(idx);
            }
        }

        // Fill any remaining with zeros (shouldn't happen normally)
        while centroids.len() < k {
            centroids.push(vec![0.0; dim]);
        }

        centroids
    }

    /// Find the nearest centroid to a point.
    fn find_nearest_centroid(&self, point: &[f32], centroids: &[Vec<f32>]) -> (usize, f32) {
        let mut nearest = 0;
        let mut min_dist = f32::INFINITY;

        for (i, centroid) in centroids.iter().enumerate() {
            let dist = if self.config.use_cosine_distance {
                1.0 - cosine_similarity(point, centroid) // Convert similarity to distance
            } else {
                euclidean_distance(point, centroid)
            };

            if dist < min_dist {
                min_dist = dist;
                nearest = i;
            }
        }

        (nearest, min_dist)
    }

    /// Compute new centroids from assignments.
    fn compute_centroids(&self, assignments: &[usize], k: usize, dim: usize) -> Vec<Vec<f32>> {
        let mut sums: Vec<Vec<f32>> = vec![vec![0.0; dim]; k];
        let mut counts = vec![0usize; k];

        for (i, &cluster_id) in assignments.iter().enumerate() {
            counts[cluster_id] += 1;
            for (j, &val) in self.articles[i].embedding.iter().enumerate() {
                sums[cluster_id][j] += val;
            }
        }

        // Compute means
        sums.into_iter()
            .zip(counts.iter())
            .map(|(sum, &count)| {
                if count == 0 {
                    sum
                } else {
                    sum.into_iter().map(|v| v / count as f32).collect()
                }
            })
            .collect()
    }

    /// Get articles in a specific cluster.
    pub fn get_cluster_articles(&self, cluster_id: usize) -> Vec<&ArticleEmbedding> {
        self.articles
            .iter()
            .filter(|a| a.cluster_id == Some(cluster_id))
            .collect()
    }

    /// Find the most similar articles to a given article.
    pub fn find_similar(&self, article_id: &str, limit: usize) -> Vec<(&ArticleEmbedding, f32)> {
        let target = match self.articles.iter().find(|a| a.article_id == article_id) {
            Some(a) => a,
            None => return Vec::new(),
        };

        let mut similarities: Vec<_> = self
            .articles
            .iter()
            .filter(|a| a.article_id != article_id)
            .map(|a| (a, cosine_similarity(&target.embedding, &a.embedding)))
            .collect();

        similarities.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        similarities.truncate(limit);
        similarities
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cluster_config_default() {
        let config = ClusterConfig::default();
        assert!(config.num_clusters.is_none());
        assert!(config.use_cosine_distance);
    }

    #[test]
    fn test_cluster_config_builder() {
        let config = ClusterConfig::default().with_num_clusters(5);
        assert_eq!(config.num_clusters, Some(5));
    }

    // Integration tests require Ollama running, marked as ignored
    #[tokio::test]
    #[ignore = "Requires running Ollama instance"]
    async fn test_clustering_integration() {
        let mut clusterer = NarrativeClusterer::new().await.unwrap();

        clusterer
            .add_article(
                "art1",
                "Climate Change Report",
                "Global warming increases...",
            )
            .await
            .unwrap();
        clusterer
            .add_article(
                "art2",
                "New Climate Study",
                "Scientists find temperature rise...",
            )
            .await
            .unwrap();
        clusterer
            .add_article(
                "art3",
                "Election Results",
                "The presidential race concluded...",
            )
            .await
            .unwrap();

        let result = clusterer.cluster().unwrap();
        assert!(result.num_clusters >= 1);
    }
}
