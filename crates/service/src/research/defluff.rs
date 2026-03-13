//! De-Fluff research mode — extracts verifiable facts, strips opinion and rhetoric.
//!
//! This is a stub. Block-1 will replace this with the real implementation.

use crate::state::ServiceState;
use crate::types::ResearchSource;

/// Build a de-fluffed answer extracting factual claims.
///
/// Returns `None` to fall back to the default LLM answer.
/// Will be replaced by block-1 with atomic claim extraction.
pub async fn build_answer(
    _state: &ServiceState,
    _query: &str,
    _sources: &[ResearchSource],
    _search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    None
}
