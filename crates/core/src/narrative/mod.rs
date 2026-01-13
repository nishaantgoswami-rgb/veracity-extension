//! Narrative clustering and analysis.
//!
//! This module provides functionality to group articles by narrative theme
//! using semantic embeddings and clustering algorithms.
//!
//! # Overview
//!
//! The narrative clustering pipeline:
//! 1. **Embedding**: Convert article text to vector embeddings using Ollama
//! 2. **Clustering**: Group similar embeddings using K-Means
//! 3. **Labeling**: Generate descriptive labels for each cluster using LLM
//!
//! # Example
//!
//! ```ignore
//! use veracity_core::narrative::{NarrativeClusterer, ClusterConfig};
//!
//! let clusterer = NarrativeClusterer::new(ClusterConfig::default()).await?;
//!
//! // Add articles
//! clusterer.add_article("article1", "Full article text...").await?;
//! clusterer.add_article("article2", "Another article...").await?;
//!
//! // Cluster and get results
//! let clusters = clusterer.cluster().await?;
//! for cluster in &clusters {
//!     println!("Cluster: {} ({} articles)", cluster.label, cluster.article_ids.len());
//! }
//! ```

mod clustering;
mod embeddings;
mod labeler;
mod types;

pub use clustering::{ClusterConfig, NarrativeClusterer};
pub use embeddings::{EmbedderConfig, EmbeddingGenerator, OllamaEmbedder};
pub use labeler::{heuristic_label, ClusterLabeler, LabelerConfig};
pub use types::{ArticleEmbedding, ClusterResult, NarrativeCluster};
