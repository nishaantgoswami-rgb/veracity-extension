# Block 3: Deep Research Mode — Multi-Pass Query Decomposition

## Overview

Rewrite `crates/service/src/research/deep.rs` to implement true multi-pass deep research.
The current `deep_research()` does a single web search and returns a static template answer
with no LLM synthesis. This block replaces it with a three-stage pipeline: (1) LLM query
decomposition into 3–5 focused sub-questions, (2) a sequential web search per sub-question,
and (3) LLM synthesis over all aggregated results into a single comprehensive briefing.

The function signature and return type are **unchanged** — only the body of `deep.rs` is
rewritten. No other files are touched.

---

## References

- Module structure spec: `specs/research-modes/block-0-module-refactor.md`
- Current implementation: `crates/service/src/research.rs` lines 206–295 (pre-split)
  — after block-0 this lives at `crates/service/src/research/deep.rs`
- Shared LLM helpers: `crates/service/src/research/llm.rs`
  — `call_llm()`, `build_search_context()`, `strip_thinking_tags()`
- Module root: `crates/service/src/research/mod.rs`
  — `calculate_provenance()` accessible as `super::calculate_provenance`
- API caller: `crates/api/src/routes/api/research.rs`
  — `veracity_service::research::deep_research(&state.service, &body.query, body.max_depth)`
- Return type: `crates/service/src/types.rs`
  — `ResearchResult { answer, sources, mode, processing_time_ms, corpus_sources, gap_analysis }`
  — `ResearchSource { url, title, relevance_score, provenance_score, source_type, is_primary, provenance_label, is_corpus, corpus_type }`
- Web search: `crates/service/src/discovery.rs`
  — `create_web_search_from_settings(&settings)` returns `impl WebSearch`
  — `.search_web(query) -> Result<Vec<veracity_core::discovery::WebSearchResult>>`
  — `WebSearchResult { url: String, title: String, description: String }`

---

## Files to Create

None.

---

## Files to Modify

- `crates/service/src/research/deep.rs` — complete rewrite of the function body.
  The file is created by block-0 (module refactor) as a verbatim copy of the old
  implementation. This block replaces that verbatim copy with the multi-pass pipeline.

---

## Implementation Details

### Algorithm

```
deep_research(query, max_depth):
  1. Validate query is non-empty.
  2. DECOMPOSITION: call_llm(decompose_system, decompose_user, temp=0.2, max_tokens=512)
       → parse JSON array of sub-questions
       → fallback: [query] if LLM unavailable or parse fails
       → clamp to min(parsed_count, depth) sub-questions (depth defaults to 3)
  3. MULTI-PASS SEARCH: for each sub-question (sequentially):
       → search.search_web(sub_question)
       → append raw results to all_raw: Vec<WebSearchResult>
  4. DEDUPLICATION: deduplicate all_raw by URL → unique_raw
  5. BUILD SOURCES: map unique_raw.take(20) → Vec<ResearchSource>
       using calculate_provenance() for scoring
  6. SYNTHESIS: call_llm(synthesis_system, synthesis_user, temp=0.4, max_tokens=8192)
       where synthesis_user includes:
         - original query
         - sub-questions list (methodology)
         - build_search_context(unique_raw, 15)
  7. FORMAT ANSWER: combine methodology header + LLM synthesis + sources list
       fallback to template if synthesis LLM call returns None
  8. Return ResearchResult { answer, sources, mode: "deep", processing_time_ms, .. }
```

### Key Design Decisions

- **Sequential searches**: `search_web()` is `async` but searches run one after another
  (not concurrent) to avoid rate-limiting the search backend. Rust's `async` ensures
  the thread is not blocked while waiting.

- **`max_depth` controls sub-question count**: The `depth` parameter (default 3) caps how
  many sub-questions are actually searched. If the LLM returns 5 sub-questions but
  `depth == 3`, only the first 3 are searched. This lets callers control cost/latency.

- **JSON parse fallback**: The decomposition prompt asks for a JSON array. If the LLM
  is unavailable, returns malformed JSON, or returns an empty array, the code falls back
  to `vec![query.to_string()]` — a single search on the original query. The result is
  still valid deep research output, just without decomposition.

- **Deduplication by URL**: Results from multiple sub-searches may overlap. A `HashSet`
  of seen URLs ensures each URL appears only once in the final `sources` list. The first
  occurrence (from whichever sub-search found it first) is kept.

- **Source cap at 20**: After deduplication, the first 20 results are converted to
  `ResearchSource`. This keeps the response payload bounded.

- **Context cap at 15 for synthesis**: `build_search_context()` is called with `max=15`
  to stay within typical LLM context windows. This selects the first 15 unique results
  in the order they were found.

- **Synthesis fallback**: If the synthesis LLM call returns `None` (no LLM configured,
  or the call fails), the answer is built from a static template showing methodology and
  sources — identical in structure to the old implementation but now with per-sub-question
  results listed.

---

### Complete Rewritten `deep.rs`

This is the exact file content the agent must write. No deviations.

```rust
//! Deep research mode — multi-pass query decomposition and synthesis.
//!
//! Implements three-stage pipeline:
//! 1. LLM decomposes the user query into focused sub-questions
//! 2. Web search runs for each sub-question (sequentially)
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
    let answer = synthesize_answer(state, trimmed_query, &sub_questions, &unique_raw, &sources)
        .await;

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
    let system_prompt = "You are a research planning assistant. \
        Your task is to decompose a research question into focused sub-questions \
        that together provide comprehensive coverage of the topic. \
        Respond with ONLY a JSON array of strings. \
        No explanation, no markdown, no code fences — raw JSON only. \
        Example: [\"sub-question 1\", \"sub-question 2\", \"sub-question 3\"]";

    let user_prompt = format!(
        "Decompose this research query into {depth} focused sub-questions \
        that together cover the topic from different angles. \
        Each sub-question should be specific enough to yield useful web search results. \
        Query: {query}\n\n\
        Respond with a JSON array of exactly {depth} strings.",
        depth = depth,
        query = query,
    );

    let raw = match call_llm(state, system_prompt, &user_prompt, 0.2, 512).await {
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

    let system_prompt = "You are a deep research analyst for Veracity, a fact-checking \
        and source-analysis platform. You have performed a multi-pass investigation, \
        searching multiple angles of a research question. \
        Write a comprehensive, well-structured briefing that synthesizes findings \
        from all searches. Use markdown formatting with headers. \
        Cite sources by number [1], [2], etc. \
        Cover multiple perspectives and note any tensions or gaps in the evidence. \
        Be thorough but precise — this is a research briefing, not a casual summary.";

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

    match call_llm(state, system_prompt, &user_prompt, 0.4, 8192).await {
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
```

---

## Acceptance Criteria

- [ ] `cargo check -p veracity-service` passes with no errors or warnings
- [ ] `cargo check -p veracity-api` passes (the API route still calls the same signature)
- [ ] The file at `crates/service/src/research/deep.rs` contains the rewritten implementation
- [ ] `deep_research()` function signature is unchanged:
      `pub async fn deep_research(state: &ServiceState, query: &str, max_depth: Option<u8>) -> ServiceResult<ResearchResult>`
- [ ] The `decompose_query()` helper is present and private (`async fn`, not `pub`)
- [ ] The `synthesize_answer()` helper is present and private (`async fn`, not `pub`)
- [ ] The `build_template_answer()` helper is present and private (`fn`, not `pub`)
- [ ] When `call_llm` returns `None` during decomposition, the fallback is `vec![query.to_string()]`
- [ ] When `call_llm` returns malformed JSON during decomposition, `tracing::warn!` is emitted and the fallback is `vec![query.to_string()]`
- [ ] When depth is 3 and the LLM returns 5 sub-questions, only 3 are searched
- [ ] Results from multiple sub-searches are deduplicated by URL (first occurrence wins)
- [ ] Synthesis LLM call uses temperature `0.4`, decomposition uses temperature `0.2`
- [ ] Synthesis LLM call uses `max_tokens = 8192`, decomposition uses `max_tokens = 512`
- [ ] When synthesis `call_llm` returns `None`, `build_template_answer()` is used
- [ ] `ResearchResult.mode` is `"deep"` in all code paths
- [ ] `ResearchResult.corpus_sources` is always an empty `Vec`
- [ ] `ResearchResult.gap_analysis` is always `None`
- [ ] No `unwrap()` or `expect()` in production code paths
- [ ] Search failures for individual sub-questions are logged with `tracing::warn!` and do not abort the entire operation
- [ ] `std::collections::HashSet` is used for URL deduplication

---

## Dependencies

- Blocks this depends on: **block-0** (module refactor must be complete — `deep.rs` must
  exist as a module file with correct imports before this block can rewrite its body)
- Blocks this is blocked by: none beyond block-0
- This blocks: nothing (other research mode blocks are independent)
- No new Cargo.toml dependencies required — uses only `std::collections::HashSet`,
  `serde_json` (already a transitive dependency via `veracity-core`), and the existing
  `call_llm` / `build_search_context` / `strip_thinking_tags` helpers from `super::llm`
