# Block 5: Corpus Mode — LLM Cross-Reference Synthesis

## Overview

Enhance `crates/service/src/research/corpus.rs` to synthesize a cross-referenced analysis
using the configured LLM after the existing data-gathering phase completes. The current
implementation collects saved articles, active topics, and subscriptions from the user's
corpus, populates `corpus_sources` and `gap_analysis`, then outputs a static template listing
"Your Personal Sources" and "Web Sources". This block adds a fourth step: once all data is
gathered, call the LLM with both corpus-source summaries and web-result descriptions to
produce a four-section synthesized report. If the LLM call fails or no LLM is configured,
the function falls back to the existing template output exactly as today.

Inspired by Elicit's literature matrix and Consensus's AI corpus analysis, the synthesis
surfaces agreements, contradictions, and gaps between what the user has saved and what
the broader web reports — giving the user an integrated view they cannot get by reading
either source set alone.

## References

- Block 0 spec: `specs/research-modes/block-0-module-refactor.md` — full module layout
- Current source (pre-module): `crates/service/src/research.rs` lines 474–584
- Shared LLM helper: `crates/service/src/research/llm.rs` — `call_llm()`, `build_search_context()`
- Types: `crates/service/src/types.rs` — `CorpusSource`, `GapAnalysis`, `ResearchSource`
- Module root: `crates/service/src/research/mod.rs` — `calculate_article_relevance()`

## Files to Create

None.

## Files to Modify

```
crates/service/src/research/corpus.rs  — replace the complete file with the implementation below
```

---

## Implementation Details

### `corpus.rs` — Complete Rewrite

The file below preserves the ENTIRE existing data-gathering logic (topics, articles,
subscriptions, corpus_sources building, gap_analysis) and adds the LLM synthesis step
after all data has been gathered. The function signature is unchanged.

```rust
//! Corpus research mode — combines saved articles/topics/subscriptions with web results.
//!
//! Data-gathering phase: identical to the original implementation.
//! Synthesis phase (new): calls the LLM to produce a cross-referenced analysis using
//! both corpus-source summaries and web-search descriptions as context.
//! Falls back to the original template if the LLM call fails or is unconfigured.

use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{CorpusSource, GapAnalysis, ResearchSource};

use super::calculate_article_relevance;

/// Build corpus answer combining saved articles, topics, subscriptions, and web sources.
///
/// Returns `ServiceResult<(String, usize)>` where the `usize` is the total source count
/// (corpus + web). The function NEVER fails due to LLM availability; any LLM error
/// causes a silent fallback to the template answer.
pub async fn build_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    corpus_sources: &mut Vec<CorpusSource>,
    gap_analysis: &mut Option<GapAnalysis>,
) -> ServiceResult<(String, usize)> {
    // ── Phase 1: Topic matching ──────────────────────────────────────────────
    // Find active topics whose name or query overlaps with the user query.
    // corpus_topics is used only to populate gap_analysis.corpus_only_topics.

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

    // ── Phase 2: Saved article search ────────────────────────────────────────
    // Full-text search up to 10 articles; add those with relevance > 0 to
    // corpus_sources. The first 200 chars of article.text become the summary.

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

    // ── Phase 3: Subscription matching ───────────────────────────────────────
    // Find active subscriptions whose name overlaps with the query.
    // Uses fixed relevance_score=70, provenance_score=50 (unchanged).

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

    // ── Phase 4: Gap analysis ────────────────────────────────────────────────
    // Populated from the data gathered above. Unchanged from original.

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

    // ── Phase 5: LLM synthesis (new) ─────────────────────────────────────────
    // Try to synthesize a cross-referenced analysis. Falls back to the template
    // on any failure (LLM unavailable, empty response, network error).

    let total = sources.len() + corpus_sources.len();

    if let Some(synthesized) =
        synthesize_cross_reference(state, query, sources, corpus_sources).await
    {
        return Ok((synthesized, total));
    }

    // ── Fallback: original template answer ────────────────────────────────────
    // Identical output to the pre-enhancement implementation.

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

    Ok((answer, total))
}

/// Attempt LLM cross-reference synthesis.
///
/// Builds a prompt from corpus-source summaries and web-search descriptions,
/// then calls the shared LLM helper. Returns `None` on any failure so the
/// caller can fall back to the template.
///
/// The LLM is instructed to produce exactly four sections:
///   1. Your Sources Say    — key findings from the user's saved corpus
///   2. Web Sources Add     — new information from web results not in the corpus
///   3. Agreements & Contradictions — where the two source sets align and conflict
///   4. Synthesis           — combined analysis
async fn synthesize_cross_reference(
    state: &ServiceState,
    query: &str,
    web_sources: &[ResearchSource],
    corpus_sources: &[CorpusSource],
) -> Option<String> {
    // Build corpus context from CorpusSource summaries.
    // Include title, corpus_type, relevance, and the summary snippet.
    let mut corpus_context = String::new();
    for (i, cs) in corpus_sources.iter().enumerate() {
        corpus_context.push_str(&format!(
            "[C{}] {} ({})\n",
            i + 1,
            cs.title,
            cs.corpus_type
        ));
        corpus_context.push_str(&format!("    Relevance: {}%\n", cs.relevance_score));
        if let Some(ref summary) = cs.summary {
            let snippet = summary.trim();
            if !snippet.is_empty() {
                corpus_context.push_str(&format!("    Excerpt: {}\n", snippet));
            }
        }
        corpus_context.push_str(&format!("    URL: {}\n\n", cs.url));
    }

    // Build web context from ResearchSource titles and URLs.
    // ResearchSource does not carry a description field so we use title + provenance_label.
    let mut web_context = String::new();
    for (i, s) in web_sources.iter().enumerate() {
        web_context.push_str(&format!("[W{}] {}\n", i + 1, s.title));
        web_context.push_str(&format!(
            "    Type: {} | Provenance: {}\n",
            s.source_type, s.provenance_label
        ));
        web_context.push_str(&format!("    URL: {}\n\n", s.url));
    }

    // Do not call the LLM if there is no meaningful context to cross-reference.
    // At least one side must have content.
    if corpus_context.is_empty() && web_context.is_empty() {
        tracing::debug!("Corpus synthesis skipped: no sources to cross-reference");
        return None;
    }

    let system_prompt = "You are a research librarian for Veracity, a fact-checking and \
        source-analysis platform. You have access to a user's personal research corpus \
        (saved articles and subscriptions) alongside live web search results. Your task \
        is to produce a cross-referenced analysis that helps the user understand what \
        their saved sources say, what new information the web adds, and where the two \
        source sets agree or conflict. Be precise, factual, and concise. Use markdown \
        formatting. Cite corpus sources as [C1], [C2], etc. and web sources as [W1], \
        [W2], etc. Produce exactly four sections in this order: \
        ### Your Sources Say, ### Web Sources Add, \
        ### Agreements & Contradictions, ### Synthesis.";

    let user_prompt = build_corpus_prompt(query, &corpus_context, &web_context);

    let raw = super::llm::call_llm(state, system_prompt, &user_prompt, 0.3, 16384).await?;

    // Wrap the LLM output in a consistent header so the frontend extractAnswer
    // function can locate it, and append source lists for reference.
    let mut answer = format!(
        "## Corpus Research: {}\n\nCombined from your library and the web.\n\n",
        query
    );
    answer.push_str(&raw);
    answer.push_str("\n\n");

    // Append labelled source lists so the user can follow citations.
    if !corpus_sources.is_empty() {
        answer.push_str("---\n\n### Your Personal Sources:\n\n");
        for (i, cs) in corpus_sources.iter().enumerate() {
            answer.push_str(&format!(
                "[C{}] **{}** ({}) — Relevance: {}% | [View]({})\n",
                i + 1,
                cs.title,
                cs.corpus_type,
                cs.relevance_score,
                cs.url
            ));
        }
        answer.push('\n');
    }

    if !web_sources.is_empty() {
        answer.push_str("### Web Sources:\n\n");
        for (i, s) in web_sources.iter().enumerate() {
            answer.push_str(&format!("[W{}] [{}]({})\n", i + 1, s.title, s.url));
        }
    }

    Some(answer)
}

/// Assemble the user-facing LLM prompt from the three context strings.
///
/// Separated into its own function so the prompt structure is easy to read
/// and modify without touching the async call path.
fn build_corpus_prompt(query: &str, corpus_context: &str, web_context: &str) -> String {
    let mut prompt = format!("Research query: {}\n\n", query);

    if !corpus_context.is_empty() {
        prompt.push_str("## Your Saved Sources:\n\n");
        prompt.push_str(corpus_context);
    } else {
        prompt.push_str("## Your Saved Sources:\n\n(none relevant to this query)\n\n");
    }

    if !web_context.is_empty() {
        prompt.push_str("## Web Search Results:\n\n");
        prompt.push_str(web_context);
    } else {
        prompt.push_str("## Web Search Results:\n\n(no web results available)\n\n");
    }

    prompt.push_str(
        "Produce a cross-referenced analysis with exactly four sections:\n\
        1. ### Your Sources Say — key findings from the saved corpus\n\
        2. ### Web Sources Add — information from web results not in the corpus\n\
        3. ### Agreements & Contradictions — where both source sets align and where they conflict\n\
        4. ### Synthesis — combined analysis integrating all sources\n",
    );

    prompt
}
```

---

## Acceptance Criteria

- [ ] All existing data-gathering logic is preserved verbatim (topic search, article search,
      subscription search, `corpus_sources` building, `gap_analysis` population)
- [ ] When `synthesize_cross_reference` returns `Some(answer)`, the function returns that
      answer and skips the template
- [ ] When `synthesize_cross_reference` returns `None` (LLM unavailable, empty response,
      or call error), the function returns the original template answer unchanged
- [ ] LLM synthesis is skipped (returns `None` immediately) when both `corpus_context` and
      `web_context` are empty
- [ ] The synthesized answer contains the header
      `## Corpus Research: {query}\n\nCombined from your library and the web.`
- [ ] The synthesized answer appends labelled source lists (`[C1]…`, `[W1]…`) after the LLM output
- [ ] The LLM is called with `temperature: 0.3`, `max_tokens: 16384`
- [ ] The function signature `pub async fn build_answer(state, query, sources, corpus_sources, gap_analysis) -> ServiceResult<(String, usize)>` is unchanged
- [ ] `total` returned as the `usize` is `sources.len() + corpus_sources.len()` (unchanged)
- [ ] No `unwrap()` or `expect()` in production paths
- [ ] `cargo check -p veracity-service` passes

## Dependencies

- Blocks this depends on: Block 0 (module refactor) — `corpus.rs` must exist as
  `crates/service/src/research/corpus.rs` with `super::llm::call_llm` resolvable
- Blocks this blocks: none
- No new `Cargo.toml` dependencies required
