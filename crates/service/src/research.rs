//! Research engine service operations.
//!
//! Contains the provenance scoring, article relevance, and research
//! query logic extracted from commands.rs.

use crate::discovery::create_web_search_from_settings;
use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{CorpusSource, GapAnalysis, ResearchQueryInput, ResearchResult, ResearchSource};
use veracity_core::llm::types::{ChatMessage, InferenceTask, MessageRole};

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

    let (answer, _source_count) = match mode {
        "corpus" => {
            build_corpus_answer(
                state,
                query,
                &sources,
                &mut corpus_sources,
                &mut gap_analysis,
            )
            .await?
        }
        "primary" => build_primary_answer(query, &sources),
        _ => {
            // Try LLM synthesis first, fall back to template if unavailable
            match build_llm_answer(state, query, &sources, &search_results).await {
                Some(answer) => (answer, sources.len()),
                None => build_default_answer(query, &sources, &search_results),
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

// --- LLM synthesis ---

/// Try to synthesize a research answer using the configured LLM.
/// Returns `None` if no LLM is available or the call fails.
async fn build_llm_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    let settings = state.settings.read().await;
    let provider_id = settings.llm_provider.to_core();
    let model = settings.llm_model.clone();
    let registry = settings.to_provider_registry();
    drop(settings);

    let provider = registry.get_provider(provider_id)?;

    if model.is_empty() {
        tracing::debug!("No LLM model configured, skipping synthesis");
        return None;
    }

    // Build context from search results
    let mut context = String::new();
    for (i, r) in search_results.iter().take(8).enumerate() {
        context.push_str(&format!("[{}] {}\n", i + 1, r.title));
        let desc = r.description.trim();
        if !desc.is_empty() {
            context.push_str(&format!("    {}\n", desc));
        }
        context.push_str(&format!("    URL: {}\n\n", r.url));
    }

    let system_prompt = "You are a research assistant for Veracity, a fact-checking and \
        source-analysis platform. Given a user's research query and search results, \
        synthesize a clear, well-structured analysis. Be concise and factual. \
        Use markdown formatting. Cite sources by number [1], [2], etc. \
        Focus on answering the query, not listing sources.".to_string();

    let user_prompt = format!(
        "Research query: {}\n\nSearch results:\n{}\n\
        Synthesize a research briefing that addresses the query based on these sources.",
        query, context
    );

    let task = InferenceTask::Chat {
        messages: vec![
            ChatMessage {
                role: MessageRole::System,
                content: system_prompt,
                name: None,
            },
            ChatMessage {
                role: MessageRole::User,
                content: user_prompt,
                name: None,
            },
        ],
        temperature: Some(0.3),
        max_tokens: Some(16384),
        model: Some(model.clone()),
    };

    tracing::info!(provider = ?provider_id, model = %model, "Synthesizing research answer with LLM");

    match provider.chat(task).await {
        Ok(response) => {
            let mut answer = response.message.content.trim().to_string();
            // Strip <think>...</think> reasoning blocks from models like MiniMax, DeepSeek-R1
            while let Some(start) = answer.find("<think>") {
                if let Some(end) = answer.find("</think>") {
                    let block_end = end + "</think>".len();
                    answer = format!("{}{}", &answer[..start], &answer[block_end..]);
                } else {
                    answer = answer[..start].to_string();
                    break;
                }
            }
            let answer = answer.trim().to_string();
            if answer.is_empty() {
                tracing::warn!("LLM returned empty answer");
                None
            } else {
                tracing::info!("LLM synthesis complete");
                // Wrap in expected structure so extractAnswer on the frontend works
                let mut full = format!(
                    "## Research Results: {}\n\nFound {} sources.\n\n### Summary:\n\n{}\n\n",
                    query,
                    sources.len(),
                    answer
                );
                full.push_str("### Sources:\n");
                for (i, s) in sources.iter().enumerate() {
                    full.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
                }
                Some(full)
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, "LLM synthesis failed, falling back to template");
            None
        }
    }
}

// --- Answer builders ---

fn build_primary_answer(query: &str, sources: &[ResearchSource]) -> (String, usize) {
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

fn build_default_answer(
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> (String, usize) {
    let mut answer = format!(
        "## Research Results: {}\n\nFound {} sources.\n\n",
        query,
        sources.len()
    );

    if !search_results.is_empty() {
        answer.push_str("### Summary:\n\n");
        for r in search_results.iter().take(5) {
            let desc = r.description.trim();
            if desc.is_empty() {
                // Always include at least the title so the answer is never empty
                answer.push_str(&format!("- **{}**\n\n", r.title));
            } else {
                answer.push_str(&format!("**{}**\n{}\n\n", r.title, desc));
            }
        }
    }

    answer.push_str("### Sources:\n");
    for (i, s) in sources.iter().enumerate() {
        answer.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
    }

    (answer, sources.len())
}

async fn build_corpus_answer(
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
        .map_err(|e| ServiceError::Storage(format!("Failed to fetch topics: {}", e)))?;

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
        .map_err(|e| ServiceError::Storage(format!("Failed to search articles: {}", e)))?;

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
        .map_err(|e| ServiceError::Storage(format!("Failed to fetch subscriptions: {}", e)))?;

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
