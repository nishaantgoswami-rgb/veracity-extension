//! # Content Extraction Module
//!
//! Deterministic article extraction pipeline that runs before any LLM call.
//!
//! ## Modules
//!
//! - [`canonical_url`]: URL normalization and redirect resolution
//! - [`article_pipeline`]: Main pipeline orchestrating extraction
//! - [`source_classifier`]: Classify sources as primary/secondary/tertiary
//! - [`weak_signals`]: Heuristic detection of weak sourcing

mod article_pipeline;
mod canonical_url;
mod source_classifier;
mod weak_signals;

pub use article_pipeline::{ArticlePipeline, ExtractedArticle};
pub use canonical_url::CanonicalUrl;
pub use source_classifier::{SourceClassification, SourceClassifier};
pub use weak_signals::{WeakSignal, WeakSignalDetector};
