//! Primary source research mode — provenance-sorted results.
//!
//! This is a stub. Block-4 will replace build_answer() with LLM synthesis.

use crate::types::ResearchSource;

/// Build primary source answer with LLM synthesis.
///
/// Returns `None` to fall back to template. Block-4 will replace this.
pub async fn build_answer(
    _state: &crate::state::ServiceState,
    _query: &str,
    _sources: &[ResearchSource],
    _search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    None
}

/// Template-based primary source answer (fallback when no LLM).
pub fn build_template_answer(query: &str, sources: &[ResearchSource]) -> (String, usize) {
    let mut sorted_sources = sources.to_vec();
    sorted_sources.sort_by(|a, b| b.provenance_score.cmp(&a.provenance_score));

    let primary_sources: Vec<_> = sorted_sources.iter().filter(|s| s.is_primary).collect();
    let mut answer = format!(
        "## Primary Source Research: {}\n\nFound {} sources, {} primary.\n\n",
        query,
        sorted_sources.len(),
        primary_sources.len()
    );

    if !primary_sources.is_empty() {
        answer.push_str("### Primary Sources:\n\n");
        for (i, s) in primary_sources.iter().enumerate() {
            answer.push_str(&format!(
                "{}. **[{}]({})** [{}]\n",
                i + 1,
                s.title,
                s.url,
                s.provenance_label
            ));
        }
        answer.push('\n');
    }

    let secondary: Vec<_> = sorted_sources.iter().filter(|s| !s.is_primary).collect();
    if !secondary.is_empty() {
        answer.push_str("### Secondary Sources:\n");
        for (i, s) in secondary.iter().take(5).enumerate() {
            answer.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
        }
    }

    (answer, sorted_sources.len())
}
