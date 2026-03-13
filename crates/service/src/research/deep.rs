//! Deep research mode — multi-pass query decomposition and synthesis.
//!
//! Implements three-stage pipeline:
//! 1. LLM decomposes the user query into focused sub-questions
//! 2. Web search runs for each sub-question (sequential)
//! 3. LLM synthesizes a comprehensive briefing from all results

use std::collections::HashSet;

use crate::discovery::create_web_search_from_settings;
use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{ResearchResult, ResearchSource};

use super::calculate_provenance;
use super::llm::{build_search_context, call_llm, strip_thinking_tags};

/// Deep research mode — multi-pass query decomposition and LLM synthesis.
///
/// # Stages
/// 1. **Decomposition**: LLM breaks the query into 3–5 focused sub-questions.
/// 2. **Multi-pass search**: One web search per sub-question (sequential).
/// 3. **Aggregation**: Results merged and deduplicated by URL.
/// 4. **Synthesis**: LLM writes a comprehensive briefing from all results.
///
/// Falls back gracefully at each stage if no LLM is configured or calls fail.
pub async fn deep_research(
    state: &ServiceState,
    query: &str,
    max_depth: Option<u8>,
) -> ServiceResult<ResearchResult> {
    use std::time::Instant;

    let start = Instant::now();
    let depth = max_depth.unwrap_or(3) as usize;
    let trimmed_query = query.trim();

    if trimmed_query.is_empty() {
        return Err(ServiceError::InvalidInput(
            "Query cannot be empty".to_string(),
        ));
    }

    tracing::info!(query = %trimmed_query, depth = depth, "Starting deep research");

    // ── Stage 1: Query Decomposition ────────────────────────────────────────
    let sub_questions = decompose_query(state, trimmed_query, depth).await;

    tracing::info!(
        sub_questions = ?sub_questions,
        "Deep research sub-questions"
    );

    // ── Stage 2: Multi-Pass Search ───────────────────────────────────────────
    let settings = state.settings.read().await;
    let search = create_web_search_from_settings(&settings);
    drop(settings);

    let mut all_raw: Vec<veracity_core::discovery::WebSearchResult> = Vec::new();

    for (i, sub_q) in sub_questions.iter().enumerate() {
        tracing::info!(
            sub_question = %sub_q,
            pass = i + 1,
            total = sub_questions.len(),
            "Deep research search pass"
        );

        match search.search_web(sub_q).await {
            Ok(results) => {
                tracing::debug!(
                    sub_question = %sub_q,
                    count = results.len(),
                    "Sub-question search returned results"
                );
                all_raw.extend(results);
            }
            Err(e) => {
                // Log but continue — other sub-questions may still succeed.
                tracing::warn!(
                    sub_question = %sub_q,
                    error = %e,
                    "Sub-question search failed, skipping"
                );
            }
        }
    }

    // ── Stage 3: Deduplication ───────────────────────────────────────────────
    let mut seen_urls: HashSet<String> = HashSet::new();
    let unique_raw: Vec<veracity_core::discovery::WebSearchResult> = all_raw
        .into_iter()
        .filter(|r| seen_urls.insert(r.url.clone()))
        .collect();

    tracing::info!(
        unique_sources = unique_raw.len(),
        "Deep research deduplication complete"
    );

    // Build ResearchSource list (cap at 20 to keep payload bounded).
    let sources: Vec<ResearchSource> = unique_raw
        .iter()
        .take(20)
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

    // ── Stage 4: LLM Synthesis ───────────────────────────────────────────────
    let answer =
        synthesize_answer(state, trimmed_query, &sub_questions, &unique_raw, &sources).await;

    let processing_time = start.elapsed().as_millis() as u64;

    tracing::info!(
        query = %trimmed_query,
        depth = depth,
        sources = sources.len(),
        processing_time_ms = processing_time,
        "Deep research complete"
    );

    Ok(ResearchResult {
        answer,
        sources,
        mode: "deep".to_string(),
        processing_time_ms: processing_time,
        corpus_sources: Vec::new(),
        gap_analysis: None,
    })
}

// ── Private helpers ──────────────────────────────────────────────────────────

/// Use the LLM to decompose a query into focused sub-questions.
///
/// Sends a JSON-output prompt asking for an array of sub-questions.
/// Returns a `Vec<String>` of length 1..=`depth`.
///
/// Falls back to `vec![query.to_string()]` if:
/// - No LLM is configured
/// - The LLM call fails
/// - The response cannot be parsed as a JSON array of strings
/// - The parsed array is empty
async fn decompose_query(state: &ServiceState, query: &str, depth: usize) -> Vec<String> {
    let date = super::llm::current_date_context();
    let system_prompt = format!("{} You are a research planning assistant. \
        Your task is to decompose a research question into focused sub-questions \
        that together provide comprehensive coverage of the topic. \
        Respond with ONLY a JSON array of strings. \
        No explanation, no markdown, no code fences — raw JSON only. \
        Example: [\"sub-question 1\", \"sub-question 2\", \"sub-question 3\"]", date);

    let user_prompt = format!(
        "Decompose this research query into {depth} focused sub-questions \
        that together cover the topic from different angles. \
        Each sub-question should be specific enough to yield useful web search results. \
        Query: {query}\n\n\
        Respond with a JSON array of exactly {depth} strings.",
        depth = depth,
        query = query,
    );

    let raw = match call_llm(state, &system_prompt, &user_prompt, 0.2, 512).await {
        Some(text) => text,
        None => {
            tracing::debug!("LLM unavailable for decomposition, using original query");
            return vec![query.to_string()];
        }
    };

    // Strip any residual thinking tags before parsing.
    let cleaned = strip_thinking_tags(&raw);

    // Parse JSON array. Accept any well-formed JSON array of strings.
    match serde_json::from_str::<Vec<String>>(&cleaned) {
        Ok(questions) if !questions.is_empty() => {
            // Clamp to `depth` sub-questions.
            let clamped: Vec<String> = questions.into_iter().take(depth).collect();
            tracing::debug!(count = clamped.len(), "Parsed sub-questions from LLM");
            clamped
        }
        Ok(_) => {
            // Parsed successfully but empty array.
            tracing::warn!("LLM returned empty sub-question array, using original query");
            vec![query.to_string()]
        }
        Err(e) => {
            tracing::warn!(
                error = %e,
                raw = %cleaned,
                "Failed to parse sub-questions JSON, using original query"
            );
            vec![query.to_string()]
        }
    }
}

/// Synthesize a comprehensive answer from all search results using the LLM.
///
/// Builds a context string from the deduplicated results and sends it to the
/// LLM along with the methodology (sub-questions used). Returns a formatted
/// markdown string.
///
/// Falls back to a static template if the LLM is unavailable or the call fails.
async fn synthesize_answer(
    state: &ServiceState,
    query: &str,
    sub_questions: &[String],
    unique_raw: &[veracity_core::discovery::WebSearchResult],
    sources: &[ResearchSource],
) -> String {
    // Build methodology string for the prompt and the answer header.
    let methodology = sub_questions
        .iter()
        .enumerate()
        .map(|(i, q)| format!("{}. {}", i + 1, q))
        .collect::<Vec<_>>()
        .join("\n");

    let date = super::llm::current_date_context();
    let system_prompt = format!("{} You are a deep research analyst for Veracity, a fact-checking \
        and source-analysis platform. You have performed a multi-pass investigation, \
        searching multiple angles of a research question. \
        Write a comprehensive, well-structured briefing that synthesizes findings \
        from all searches. Use ONLY the provided search results — do NOT rely on training data. \
        Use markdown formatting with headers. \
        Cite sources by number [1], [2], etc. \
        Cover multiple perspectives and note any tensions or gaps in the evidence. \
        Be thorough but precise — this is a research briefing, not a casual summary.", date);

    // Use at most 15 unique results as context to stay within LLM context limits.
    let context = build_search_context(unique_raw, 15);

    let user_prompt = format!(
        "Research query: {query}\n\n\
        Sub-questions investigated:\n{methodology}\n\n\
        Search results from all passes:\n{context}\n\
        Write a comprehensive research briefing that addresses the original query \
        by synthesizing findings from all sub-questions. \
        Structure the answer with: an executive summary, key findings organized \
        by theme or sub-question, and a conclusion noting any gaps.",
        query = query,
        methodology = methodology,
        context = context,
    );

    match call_llm(state, &system_prompt, &user_prompt, 0.4, 8192).await {
        Some(synthesis) => {
            // Wrap synthesis in the standard deep research header + sources footer.
            let mut answer = format!(
                "## Deep Research: {query}\n\n\
                **Methodology**: Investigated {n} sub-questions across {s} unique sources.\n\n\
                ### Sub-questions Investigated:\n\n{methodology}\n\n\
                ---\n\n\
                {synthesis}\n\n",
                query = query,
                n = sub_questions.len(),
                s = sources.len(),
                methodology = methodology,
                synthesis = synthesis,
            );
            answer.push_str("### Sources Analyzed:\n\n");
            for (i, s) in sources.iter().enumerate() {
                let primary_badge = if s.is_primary { " [PRIMARY]" } else { "" };
                answer.push_str(&format!(
                    "{}. [{}]({}){} — {}\n",
                    i + 1,
                    s.title,
                    s.url,
                    primary_badge,
                    s.provenance_label,
                ));
            }
            answer
        }
        None => {
            // No LLM available — build a static template answer.
            build_template_answer(query, sub_questions, unique_raw, sources)
        }
    }
}

/// Template-based fallback answer when no LLM synthesis is available.
fn build_template_answer(
    query: &str,
    sub_questions: &[String],
    unique_raw: &[veracity_core::discovery::WebSearchResult],
    sources: &[ResearchSource],
) -> String {
    let mut answer = format!(
        "## Deep Research: {}\n\nComprehensive research sweep across {} sub-questions.\n\n",
        query,
        sub_questions.len(),
    );

    answer.push_str("### Methodology:\n");
    for (i, q) in sub_questions.iter().enumerate() {
        answer.push_str(&format!("{}. {}\n", i + 1, q));
    }
    answer.push('\n');

    if !unique_raw.is_empty() {
        answer.push_str("### Key Findings:\n\n");
        for r in unique_raw.iter().take(8) {
            let desc = r.description.trim();
            if !desc.is_empty() {
                answer.push_str(&format!("**{}**\n{}\n\n", r.title, desc));
            } else {
                answer.push_str(&format!("**{}**\n\n", r.title));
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
            primary_badge,
        ));
    }

    answer
}
