//! Compare Narratives mode — framing analysis across sources.
//!
//! This is a stub. Block-2 will replace this with the real implementation.

use crate::state::ServiceState;
use crate::types::ResearchSource;

/// Build a narrative comparison answer.
///
/// Returns `None` to fall back to the default LLM answer.
/// Will be replaced by block-2 with framing analysis.
pub async fn build_answer(
    _state: &ServiceState,
    _query: &str,
    _sources: &[ResearchSource],
    _search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    None
}
