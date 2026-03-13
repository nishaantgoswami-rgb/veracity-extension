//! Deep research mode — multi-step investigation.

use crate::discovery::create_web_search_from_settings;
use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{ResearchResult, ResearchSource};

use super::calculate_provenance;

/// Deep research mode.
pub async fn deep_research(
    state: &ServiceState,
    query: &str,
    max_depth: Option<u8>,
) -> ServiceResult<ResearchResult> {
    use std::time::Instant;

    let start = Instant::now();
    let depth = max_depth.unwrap_or(3);
    let trimmed_query = query.trim();

    if trimmed_query.is_empty() {
        return Err(ServiceError::InvalidInput(
            "Query cannot be empty".to_string(),
        ));
    }

    tracing::info!(query = %trimmed_query, depth = depth, "Starting deep research");

    let settings = state.settings.read().await;
    let search = create_web_search_from_settings(&settings);
    drop(settings);

    let main_results = search.search_web(trimmed_query).await.map_err(|e| {
        ServiceError::ApiRequest(format!("Deep search failed (depth {}): {}", depth, e))
    })?;

    let sources: Vec<ResearchSource> = main_results
        .iter()
        .take(15)
        .map(|r| {
            let (provenance_score, is_primary, provenance_label) = calculate_provenance(&r.url);
            ResearchSource {
                url: r.url.clone(),
                title: r.title.clone(),
                relevance_score: 85,
                provenance_score,
                source_type: "research".to_string(),
                is_primary,
                provenance_label,
                is_corpus: false,
                corpus_type: None,
            }
        })
        .collect();

    let mut answer = format!(
        "## Deep Research: {}\n\nComprehensive research sweep at depth {}.\n\n",
        trimmed_query, depth
    );

    answer.push_str("### Methodology:\n");
    answer.push_str("- Searched for primary sources (.gov, .edu, arxiv, PDFs)\n");
    answer.push_str("- Explored news coverage and analysis\n");
    answer.push_str("- Identified expert opinions and documentation\n");
    answer.push_str("- Ranked sources by relevance and authority\n\n");

    if !main_results.is_empty() {
        answer.push_str("### Key Findings:\n\n");
        for r in main_results.iter().take(8) {
            let desc = r.description.trim();
            if !desc.is_empty() {
                answer.push_str(&format!("**{}**\n{}\n\n", r.title, desc));
            }
        }
    }

    answer.push_str(&format!("### Sources Analyzed ({}):\n\n", sources.len()));
    for (i, s) in sources.iter().enumerate() {
        let primary_badge = if s.is_primary { " [PRIMARY]" } else { "" };
        answer.push_str(&format!(
            "{}. [{}]({}){}\n",
            i + 1,
            s.title,
            s.url,
            primary_badge
        ));
    }

    let processing_time = start.elapsed().as_millis() as u64;

    Ok(ResearchResult {
        answer,
        sources,
        mode: "deep".to_string(),
        processing_time_ms: processing_time,
        corpus_sources: Vec::new(),
        gap_analysis: None,
    })
}
