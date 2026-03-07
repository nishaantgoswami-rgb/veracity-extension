//! LLM Provider abstraction layer for Veracity.
//!
//! This module provides a capability-based interface for interacting with various
//! LLM providers (OpenAI, Anthropic, Gemini, Ollama, etc.) without hardcoding
//! provider-specific behavior in the UI.

pub mod providers;
pub mod registry;
pub mod traits;
pub mod types;

pub use registry::{ProviderConfig, ProviderRegistry};
pub use traits::LlmProvider;
pub use types::*;
