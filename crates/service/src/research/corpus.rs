//! Corpus research mode — combines saved articles with web results.
//!
//! Block-5 will add LLM synthesis to this module.

use crate::error::ServiceResult;
use crate::state::ServiceState;
use crate::types::{CorpusSource, GapAnalysis, ResearchSource};

use super::calculate_article_relevance;

/// Build corpus answer combining saved articles and web sources.
pub async fn build_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    corpus_sources: &mut Vec<CorpusSource>,
    gap_analysis: &mut Option<GapAnalysis>,
) -> ServiceResult<(String, usize)> {
    let mut corpus_topics: Vec<String> = Vec::new();
    let query_lower = query.to_lowercase();

    let all_topics = state
        .topics
        .find_active()
        .await
        .map_err(|e| crate::error::ServiceError::Storage(format!("Failed to fetch topics: {}", e)))?;

    for topic in &all_topics {
        let topic_name_lower = topic.name.to_lowercase();
        let topic_query_lower = topic.query.to_lowercase();
        if topic_name_lower.contains(&query_lower)
            || topic_query_lower.contains(&query_lower)
            || query_lower.contains(&topic_name_lower)
        {
            corpus_topics.push(topic.name.clone());
        }
    }

    let saved_articles = state
        .articles
        .search(query, 10)
        .await
        .map_err(|e| crate::error::ServiceError::Storage(format!("Failed to search articles: {}", e)))?;

    for article in &saved_articles {
        let relevance = calculate_article_relevance(query, &article.title, &article.text);
        if relevance > 0 {
            corpus_sources.push(CorpusSource {
                url: article.url.to_string(),
                title: article.title.clone(),
                source_type: "saved_article".to_string(),
                relevance_score: relevance,
                provenance_score: article.provenance_score,
                corpus_type: "saved_article".to_string(),
                summary: Some(article.text.chars().take(200).collect()),
                fetched_at: Some(article.fetched_at.to_rfc3339()),
            });
        }
    }

    let active_subs = state
        .subscriptions
        .find_active()
        .await
        .map_err(|e| crate::error::ServiceError::Storage(format!("Failed to fetch subscriptions: {}", e)))?;

    for sub in &active_subs {
        let sub_name_lower = sub.name.to_lowercase();
        if sub_name_lower.contains(&query_lower) || query_lower.contains(&sub_name_lower) {
            corpus_sources.push(CorpusSource {
                url: sub.feed_url.to_string(),
                title: sub.name.clone(),
                source_type: "subscription".to_string(),
                relevance_score: 70,
                provenance_score: 50,
                corpus_type: "subscription".to_string(),
                summary: sub.tags.first().cloned(),
                fetched_at: sub.last_fetched.map(|dt| dt.to_rfc3339()),
            });
        }
    }

    let has_corpus = !corpus_sources.is_empty();
    *gap_analysis = Some(GapAnalysis {
        has_corpus_coverage: has_corpus,
        web_only_topics: vec!["Web search provides additional perspectives".to_string()],
        corpus_only_topics: corpus_topics.clone(),
        recommendation: if has_corpus {
            "Your local corpus provides a solid foundation.".to_string()
        } else {
            "No relevant sources in corpus. Consider saving articles related to this query."
                .to_string()
        },
    });

    let mut answer = format!(
        "## Corpus Research: {}\n\nCombined from your library and the web.\n\n",
        query
    );

    if !corpus_sources.is_empty() {
        answer.push_str("### Your Personal Sources:\n\n");
        for (i, cs) in corpus_sources.iter().enumerate() {
            answer.push_str(&format!(
                "{}. **{}** ({})\n   Relevance: {}% | [View]({})\n\n",
                i + 1,
                cs.title,
                cs.corpus_type,
                cs.relevance_score,
                cs.url
            ));
        }
    }

    answer.push_str("### Web Sources:\n\n");
    for (i, s) in sources.iter().enumerate() {
        answer.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
    }

    let total = sources.len() + corpus_sources.len();
    Ok((answer, total))
}
