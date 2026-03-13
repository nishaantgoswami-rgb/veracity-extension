//! Research engine service operations.
//!
//! Contains the provenance scoring, article relevance, and research
//! query logic. Mode-specific builders live in submodules.

pub mod compare;
pub mod corpus;
pub mod deep;
pub mod defluff;
pub mod llm;
pub mod primary;

use crate::discovery::create_web_search_from_settings;
use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{CorpusSource, GapAnalysis, ResearchQueryInput, ResearchResult, ResearchSource};

// Re-export deep_research (called from API routes)
pub use deep::deep_research;

/// Calculate provenance score for a URL.
pub fn calculate_provenance(url: &str) -> (u8, bool, String) {
    let mut score: u8 = 0;
    let url_lower = url.to_lowercase();

    if url_lower.contains(".gov") {
        score += 50;
    }
    if url_lower.contains(".edu") {
        score += 45;
    }
    if url_lower.contains("arxiv.org")
        || url_lower.contains("pubmed")
        || url_lower.contains("ncbi.nlm.nih.gov")
    {
        score += 40;
    }
    if url_lower.contains(".pdf") {
        score += 25;
    }
    if url_lower.contains("github.com") && !url_lower.contains("gist") {
        score += 20;
    }
    if url_lower.contains("data.")
        || url_lower.contains("reports.")
        || url_lower.contains("documents.")
    {
        score += 15;
    }
    if url_lower.contains("whitehouse.gov")
        || url_lower.contains("congress.gov")
        || url_lower.contains("senate.gov")
        || url_lower.contains("house.gov")
    {
        score += 10;
    }
    if url_lower.contains("cdc.gov")
        || url_lower.contains("nih.gov")
        || url_lower.contains("who.int")
    {
        score += 10;
    }

    let is_primary = score >= 40;
    let label = if score >= 50 {
        "Government Document".to_string()
    } else if score >= 45 {
        "Academic/Research".to_string()
    } else if score >= 40 {
        "Primary Research".to_string()
    } else if score >= 25 {
        "Original Document".to_string()
    } else if score >= 20 {
        "Code/Data Repository".to_string()
    } else {
        "Secondary Source".to_string()
    };

    (score.min(100), is_primary, label)
}

/// Calculate relevance of a saved article to a query.
pub fn calculate_article_relevance(query: &str, title: &str, text: &str) -> u8 {
    let query_lower = query.to_lowercase();
    let title_lower = title.to_lowercase();
    let text_lower = text.to_lowercase();

    let mut score: u8 = 0;

    if title_lower.contains(&query_lower) {
        score += 50;
    }

    let query_words: Vec<&str> = query_lower.split_whitespace().collect();
    let matching_words = query_words
        .iter()
        .filter(|w| title_lower.contains(*w) || text_lower.contains(*w))
        .count();

    let word_match_ratio = if !query_words.is_empty() {
        matching_words as f32 / query_words.len() as f32
    } else {
        0.0
    };

    score += (word_match_ratio * 30.0) as u8;
    score.min(100)
}

/// Execute a research query.
pub async fn research_query(
    state: &ServiceState,
    input: ResearchQueryInput,
) -> ServiceResult<ResearchResult> {
    use std::time::Instant;

    let start = Instant::now();
    let query = input.query.trim();

    if query.is_empty() {
        return Err(ServiceError::InvalidInput(
            "Query cannot be empty".to_string(),
        ));
    }

    tracing::info!(query = %query, mode = %input.mode, "Starting research query");

    let mode = match input.mode.as_str() {
        "deep" => "deep",
        "defluff" => "defluff",
        "primary" => "primary",
        "compare" => "compare",
        "corpus" => "corpus",
        _ => "research",
    };

    let settings = state.settings.read().await;
    let search = create_web_search_from_settings(&settings);
    drop(settings);

    let search_results = search
        .search_web(query)
        .await
        .map_err(|e| ServiceError::ApiRequest(format!("Search failed in {} mode: {}", mode, e)))?;

    if search_results.is_empty() {
        tracing::warn!(query = %query, mode = %mode, "Web search returned 0 results");
        return Err(ServiceError::ApiRequest(
            "Web search returned no results. Check your search provider configuration.".to_string(),
        ));
    }

    let sources: Vec<ResearchSource> = search_results
        .iter()
        .take(10)
        .map(|r| {
            let source_type = if r.url.contains(".gov") || r.url.contains(".edu") {
                "government"
            } else if r.url.contains("substack") || r.url.contains("blog") {
                "substack"
            } else if r.url.contains("arxiv") || r.url.contains("pubmed") {
                "academic"
            } else {
                "news"
            };

            let (provenance_score, is_primary, provenance_label) = calculate_provenance(&r.url);

            ResearchSource {
                url: r.url.clone(),
                title: r.title.clone(),
                relevance_score: 75,
                provenance_score,
                source_type: source_type.to_string(),
                is_primary,
                provenance_label,
                is_corpus: false,
                corpus_type: None,
            }
        })
        .collect();

    let mut corpus_sources: Vec<CorpusSource> = Vec::new();
    let mut gap_analysis: Option<GapAnalysis> = None;

    // ── Mode dispatch ──
    let (answer, _source_count) = match mode {
        "defluff" => match defluff::build_answer(state, query, &sources, &search_results).await {
            Some(a) => (a, sources.len()),
            None => llm::build_default_answer(query, &sources, &search_results),
        },
        "compare" => match compare::build_answer(state, query, &sources, &search_results).await {
            Some(a) => (a, sources.len()),
            None => llm::build_default_answer(query, &sources, &search_results),
        },
        "primary" => match primary::build_answer(state, query, &sources, &search_results).await {
            Some(a) => (a, sources.len()),
            None => primary::build_template_answer(query, &sources),
        },
        "corpus" => {
            corpus::build_answer(
                state,
                query,
                &sources,
                &mut corpus_sources,
                &mut gap_analysis,
            )
            .await?
        }
        _ => {
            // Default: generic LLM synthesis
            match llm::build_llm_answer(state, query, &sources, &search_results).await {
                Some(answer) => (answer, sources.len()),
                None => llm::build_default_answer(query, &sources, &search_results),
            }
        }
    };

    let processing_time = start.elapsed().as_millis() as u64;

    tracing::info!(query = %query, mode = %mode, processing_time_ms = processing_time, "Research query complete");

    Ok(ResearchResult {
        answer,
        sources,
        mode: mode.to_string(),
        processing_time_ms: processing_time,
        corpus_sources,
        gap_analysis,
    })
}
