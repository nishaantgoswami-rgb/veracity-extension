# Block 0: Refactor research.rs into Module

## Overview

Split `crates/service/src/research.rs` (single 585-line file) into a module directory
`crates/service/src/research/` with separate files for each research mode. This is a
**pure refactoring** — zero behavior changes. The purpose is to enable parallel development
of mode-specific research behaviors by isolating each mode into its own file so swarm
agents don't produce merge conflicts.

## References

- Current code: `crates/service/src/research.rs`
- Service types: `crates/service/src/types.rs` (ResearchResult, ResearchSource, CorpusSource, GapAnalysis, ResearchQueryInput)
- Discovery: `crates/service/src/discovery.rs` (create_web_search_from_settings)
- LLM types: `crates/core/src/llm/types.rs` (ChatMessage, InferenceTask, MessageRole)

## Files to Create

```
crates/service/src/research/
    mod.rs          — module root: research_query(), calculate_provenance(),
                      calculate_article_relevance(), re-exports
    llm.rs          — call_llm() shared helper, strip_thinking_tags(),
                      build_llm_answer(), build_default_answer()
    deep.rs         — deep_research() (moved as-is)
    primary.rs      — build_primary_answer() (moved as-is)
    corpus.rs       — build_corpus_answer() (moved as-is)
    defluff.rs      — stub: returns None (falls back to default)
    compare.rs      — stub: returns None (falls back to default)
```

## Files to Delete

- `crates/service/src/research.rs` — replaced by `crates/service/src/research/mod.rs`

## Files to Modify

- None. `crates/service/src/lib.rs` already has `pub mod research;` which Rust resolves
  to `research/mod.rs` automatically when the directory exists.

---

## Implementation Details

### 1. `mod.rs` — Module Root

This file contains `research_query()` (the main entry point) with the mode dispatch,
plus the pure helper functions `calculate_provenance()` and `calculate_article_relevance()`.

```rust
//! Research engine service operations.
//!
//! Contains the provenance scoring, article relevance, and research
//! query logic. Mode-specific builders live in submodules.

mod compare;
mod corpus;
mod deep;
mod defluff;
mod llm;
mod primary;

use crate::discovery::create_web_search_from_settings;
use crate::error::{ServiceError, ServiceResult};
use crate::state::ServiceState;
use crate::types::{CorpusSource, GapAnalysis, ResearchQueryInput, ResearchResult, ResearchSource};

// Re-export the deep_research function (called from API routes)
pub use deep::deep_research;

/// Calculate provenance score for a URL.
pub fn calculate_provenance(url: &str) -> (u8, bool, String) {
    // EXACT same implementation as current research.rs lines 13-71
    // Copy verbatim — do not change any logic.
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
    // EXACT same implementation as current research.rs lines 74-99
    // Copy verbatim.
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
///
/// This is the main entry point. It performs web search, then dispatches
/// to the appropriate mode-specific builder for LLM synthesis.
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

    // ── Mode dispatch ──
    // Each mode has its own builder in a submodule. Modes that return
    // Option<String> fall back to build_default_answer on None.
    let (answer, _source_count) = match mode {
        "defluff" => {
            match defluff::build_answer(state, query, &sources, &search_results).await {
                Some(a) => (a, sources.len()),
                None => llm::build_default_answer(query, &sources, &search_results),
            }
        }
        "compare" => {
            match compare::build_answer(state, query, &sources, &search_results).await {
                Some(a) => (a, sources.len()),
                None => llm::build_default_answer(query, &sources, &search_results),
            }
        }
        "primary" => {
            match primary::build_answer(state, query, &sources, &search_results).await {
                Some(a) => (a, sources.len()),
                None => primary::build_template_answer(query, &sources),
            }
        }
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
```

### 2. `llm.rs` — Shared LLM Helpers

Contains the shared LLM call infrastructure used by all modes.

```rust
//! Shared LLM call helpers for research modes.

use crate::state::ServiceState;
use crate::types::ResearchSource;
use veracity_core::llm::types::{ChatMessage, InferenceTask, MessageRole};

/// Strip `<think>...</think>` reasoning blocks from model output.
/// Reasoning models (MiniMax, DeepSeek-R1, etc.) wrap chain-of-thought in these tags.
pub fn strip_thinking_tags(text: &str) -> String {
    let mut result = text.to_string();
    while let Some(start) = result.find("<think>") {
        if let Some(end) = result.find("</think>") {
            let block_end = end + "</think>".len();
            result = format!("{}{}", &result[..start], &result[block_end..]);
        } else {
            result = result[..start].to_string();
            break;
        }
    }
    result.trim().to_string()
}

/// Build a context string from search results for LLM prompts.
pub fn build_search_context(
    search_results: &[veracity_core::discovery::WebSearchResult],
    max_results: usize,
) -> String {
    let mut context = String::new();
    for (i, r) in search_results.iter().take(max_results).enumerate() {
        context.push_str(&format!("[{}] {}\n", i + 1, r.title));
        let desc = r.description.trim();
        if !desc.is_empty() {
            context.push_str(&format!("    {}\n", desc));
        }
        context.push_str(&format!("    URL: {}\n\n", r.url));
    }
    context
}

/// Call the configured LLM with a system prompt and user prompt.
///
/// Returns `None` if no LLM is configured or the call fails.
/// Handles thinking-tag stripping and empty-response detection.
///
/// This is the shared helper used by all mode-specific builders.
/// Each mode constructs its own prompts, then calls this function.
pub async fn call_llm(
    state: &ServiceState,
    system_prompt: &str,
    user_prompt: &str,
    temperature: f32,
    max_tokens: u32,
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

    let task = InferenceTask::Chat {
        messages: vec![
            ChatMessage {
                role: MessageRole::System,
                content: system_prompt.to_string(),
                name: None,
            },
            ChatMessage {
                role: MessageRole::User,
                content: user_prompt.to_string(),
                name: None,
            },
        ],
        temperature: Some(temperature),
        max_tokens: Some(max_tokens),
        model: Some(model.clone()),
    };

    tracing::info!(provider = ?provider_id, model = %model, "LLM synthesis call");

    match provider.chat(task).await {
        Ok(response) => {
            let answer = strip_thinking_tags(response.message.content.trim());
            if answer.is_empty() {
                tracing::warn!("LLM returned empty answer after stripping");
                None
            } else {
                tracing::info!("LLM synthesis complete");
                Some(answer)
            }
        }
        Err(e) => {
            tracing::warn!(error = %e, "LLM synthesis failed");
            None
        }
    }
}

/// Try to synthesize a research answer using the configured LLM.
///
/// Uses the default generic research system prompt. Returns `None` if
/// no LLM is available or the call fails.
pub async fn build_llm_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    let context = build_search_context(search_results, 8);

    let system_prompt = "You are a research assistant for Veracity, a fact-checking and \
        source-analysis platform. Given a user's research query and search results, \
        synthesize a clear, well-structured analysis. Be concise and factual. \
        Use markdown formatting. Cite sources by number [1], [2], etc. \
        Focus on answering the query, not listing sources.";

    let user_prompt = format!(
        "Research query: {}\n\nSearch results:\n{}\n\
        Synthesize a research briefing that addresses the query based on these sources.",
        query, context
    );

    let answer = call_llm(state, system_prompt, &user_prompt, 0.3, 16384).await?;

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

/// Build a template-based answer when no LLM is available.
pub fn build_default_answer(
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
```

### 3. `deep.rs` — Deep Research (Moved As-Is)

Copy the existing `deep_research()` function from research.rs lines 206-295 **verbatim**.
Change only the imports to reference the new module structure:

```rust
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
    // EXACT same implementation as current research.rs lines 206-295.
    // Copy verbatim. Only change: use `calculate_provenance` via `super::`.
    // ...
}
```

### 4. `primary.rs` — Primary Source (Moved As-Is)

```rust
//! Primary source research mode — provenance-sorted results.

use crate::types::ResearchSource;

/// Build primary source answer — template-based, sorted by provenance.
///
/// This is a placeholder that will be replaced with LLM synthesis by block-4.
pub async fn build_answer(
    _state: &crate::state::ServiceState,
    query: &str,
    sources: &[ResearchSource],
    _search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    // For now, return None so the caller uses build_template_answer().
    // Block-4 will replace this with LLM synthesis.
    let _ = (_state, query, sources, _search_results);
    None
}

/// Template-based primary source answer (fallback when no LLM).
pub fn build_template_answer(query: &str, sources: &[ResearchSource]) -> (String, usize) {
    // EXACT same implementation as current build_primary_answer()
    // in research.rs lines 405-439. Copy verbatim.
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
```

### 5. `corpus.rs` — Corpus (Moved As-Is)

```rust
//! Corpus research mode — combines saved articles with web results.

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
    // EXACT same implementation as current build_corpus_answer()
    // in research.rs lines 474-584. Copy verbatim.
    // Only change: use `calculate_article_relevance` via `super::`.
    // ...
}
```

### 6. `defluff.rs` — Stub

```rust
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
```

### 7. `compare.rs` — Stub

```rust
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
```

---

## Verification

After creating the module, these must hold true:

1. All existing behavior is preserved — no logic changes, only file reorganization
2. The public API is identical: `research::research_query()` and `research::deep_research()`
   are called the same way from `crates/api/src/routes/api/research.rs`

## Acceptance Criteria

- [ ] `cargo check -p veracity-service` passes
- [ ] `cargo check -p veracity-api` passes (API routes still compile against the public API)
- [ ] `crates/service/src/research.rs` is deleted (replaced by `research/mod.rs`)
- [ ] All 7 files exist in `crates/service/src/research/`
- [ ] `defluff::build_answer()` and `compare::build_answer()` return `None` (stub behavior)
- [ ] `primary::build_answer()` returns `None` (falls back to template)
- [ ] Existing modes (corpus, primary, deep, default) produce identical output to before
- [ ] No `unwrap()` or `expect()` in production paths

## Dependencies

- Blocks this depends on: none
- This blocks: block-1, block-2, block-3, block-4, block-5
