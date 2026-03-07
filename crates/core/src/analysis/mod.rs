//! # Analysis Module - The "Truth Engine"
//!
//! Core analysis capabilities for forensic news examination.
//!
//! ## Ports (Traits)
//! - [`DeFluffer`]: Strips emotional language, detects logical fallacies
//! - [`FactExtractor`]: Extracts subject-verb-object assertions from text
//!
//! ## Adapters (Implementations)
//! - [`OllamaDeFluffer`]: Production LLM-based implementation using Ollama
//! - [`MockDeFluffer`]: Placeholder implementation for testing
//! - [`MockFactExtractor`]: Placeholder implementation for testing

mod llm_defluffer;
mod mock_defluffer;
mod mock_fact_extractor;
mod ollama_defluffer;
mod traits;
mod types;

pub use llm_defluffer::LlmDeFluffer;
pub use mock_defluffer::MockDeFluffer;
pub use mock_fact_extractor::MockFactExtractor;
pub use ollama_defluffer::{OllamaDeFluffer, OllamaDeFlufferConfig};
pub use traits::{DeFluffer, FactExtractor};
pub use types::{
    DefluffedContent, DetectedFallacy, ExtractedFact, FactConfidence, FallacyType,
    HearsayIndicator, PhraseCategory, RemovedPhrase,
};
