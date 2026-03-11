//! Search routes: /api/search*

use axum::{
    extract::{Query, State},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;

use super::RouteResult;
use crate::AppState;
use veracity_service::types::{CategorizedWebResults, SourceDiscoveryResult, WebSearchResultInfo};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/search", get(search_web))
        .route("/search/discover", post(search_and_discover))
        // Narrative label endpoint
        .route("/narrative/label", post(generate_narrative_label))
}

#[derive(Deserialize)]
struct SearchQuery {
    q: String,
}

async fn search_web(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> RouteResult<Vec<WebSearchResultInfo>> {
    match veracity_service::discovery::search_web(&state.service, &q.q).await {
        Ok(results) => Ok(Json(results)),
        Err(e) => {
            tracing::warn!(
                query = %q.q,
                error = %e,
                "SearXNG unavailable — returning empty web search results"
            );
            Ok(Json(vec![]))
        }
    }
}

#[derive(Deserialize)]
struct SearchDiscoverBody {
    query: String,
    include_web_search: Option<bool>,
}

async fn search_and_discover(
    State(state): State<AppState>,
    Json(body): Json<SearchDiscoverBody>,
) -> RouteResult<SourceDiscoveryResult> {
    let include_web_search = body.include_web_search.unwrap_or(true);
    match veracity_service::discovery::search_and_discover(
        &state.service,
        &body.query,
        include_web_search,
        None,
    )
    .await
    {
        Ok(result) => Ok(Json(result)),
        Err(e) => {
            tracing::warn!(
                query = %body.query,
                error = %e,
                "SearXNG unavailable — returning empty discovery results"
            );
            Ok(Json(SourceDiscoveryResult {
                catalog_results: vec![],
                web_results: CategorizedWebResults::default(),
            }))
        }
    }
}

#[derive(Deserialize)]
struct NarrativeLabelBody {
    titles: Vec<String>,
}

/// Generate a heuristic narrative label from article titles.
///
/// Finds the most frequently occurring significant words across titles and
/// builds a short label. A full LLM-powered version can replace this later.
async fn generate_narrative_label(Json(body): Json<NarrativeLabelBody>) -> RouteResult<String> {
    if body.titles.is_empty() {
        return Ok(Json("Untitled Narrative".to_string()));
    }
    if body.titles.len() == 1 {
        let label: String = body.titles[0].chars().take(60).collect();
        return Ok(Json(label));
    }

    // Count word frequency across all titles (lowercase, skip stop words)
    let stop_words: std::collections::HashSet<&str> = [
        "the", "a", "an", "and", "or", "but", "in", "on", "at", "to", "for", "of", "with", "by",
        "from", "is", "are", "was", "were", "be", "been", "has", "have", "had", "do", "does",
        "did", "will", "would", "could", "should", "may", "might", "can", "this", "that", "these",
        "those", "it", "its", "not", "no", "how", "what", "when", "where", "who", "which", "why",
        "as", "if", "than", "so", "up", "out", "about", "into", "over", "after", "new", "says",
        "said",
    ]
    .into_iter()
    .collect();

    let mut word_counts: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for title in &body.titles {
        for word in title.split_whitespace() {
            let clean: String = word
                .chars()
                .filter(|c| c.is_alphanumeric())
                .collect::<String>()
                .to_lowercase();
            if clean.len() >= 3 && !stop_words.contains(clean.as_str()) {
                *word_counts.entry(clean).or_default() += 1;
            }
        }
    }

    // Pick top keywords that appear in multiple titles
    let mut ranked: Vec<_> = word_counts
        .into_iter()
        .filter(|(_, count)| *count > 1)
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1));

    let top_words: Vec<String> = ranked
        .into_iter()
        .take(4)
        .map(|(word, _)| {
            let mut c = word.chars();
            match c.next() {
                None => word,
                Some(first) => first.to_uppercase().to_string() + c.as_str(),
            }
        })
        .collect();

    let label = if top_words.is_empty() {
        body.titles[0].chars().take(60).collect()
    } else {
        top_words.join(" / ")
    };

    Ok(Json(label))
}
