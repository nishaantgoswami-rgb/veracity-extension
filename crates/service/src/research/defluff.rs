//! De-Fluff research mode — atomic claim extraction.
//!
//! Extracts verifiable factual claims from search results and separates them
//! from opinion, rhetoric, and emotional language. Inspired by Full Fact AI
//! atomic claim extraction and Microsoft Claimify.
//!
//! Output sections:
//! 1. **Verified Facts** — numbered factual claims with source citations [N]
//! 2. **Opinion & Analysis** — subjective interpretations found in sources
//! 3. **Rhetorical Flags** — loaded language, weasel words, emotional appeals
//! 4. **Unsupported Claims** — assertions made without evidence in the sources

use crate::state::ServiceState;
use crate::types::ResearchSource;

use super::llm::{build_search_context, call_llm};

/// System prompt for atomic claim extraction.
///
/// Kept as a constant so it is visible during review and easy to iterate on
/// without touching the function logic.
const SYSTEM_PROMPT: &str = r#"You are a fact-checking analyst for Veracity, a source-analysis platform. Your task is to perform atomic claim extraction on a set of search results for a given query.

Your output MUST follow this exact structure with these exact Markdown headings. Do not add any text before the first heading or after the last section.

## Verified Facts

A numbered list of discrete, verifiable factual claims found across the sources. Each claim must be:
- A single atomic statement (one fact per line)
- Cited with source numbers in brackets, e.g. [1] or [1][3]
- Worded neutrally without editorial framing
- Concretely verifiable in principle (names, dates, quantities, events, policies)

Format each item as:
1. <factual claim> [N]

If no verifiable facts are present in the sources, write: _No verifiable facts found in sources._

## Opinion & Analysis

A bulleted list of subjective interpretations, editorial commentary, expert opinions, and analytical conclusions found in the sources. Label the type of each item in bold.

Format each item as:
- **[Opinion | Analysis | Expert view | Prediction]** <content> [N]

If none are present, write: _No opinion or analysis detected._

## Rhetorical Flags

A bulleted list of rhetorical devices, loaded language, and logical fallacies detected in the source descriptions. For each flag, name the technique and quote the phrase.

Techniques to detect (non-exhaustive):
- Loaded language / emotionally charged wording
- Weasel words ("some say", "many believe", "experts warn")
- False dichotomy (presenting only two options)
- Appeal to fear or urgency
- Vague quantifiers ("massive", "tiny", "overwhelming")
- Unattributed attribution ("sources say", "insiders report")

Format each item as:
- **[Technique]**: "<quoted phrase>" — [N]

If none are detected, write: _No rhetorical flags detected._

## Unsupported Claims

A numbered list of assertions made in the sources that lack corroborating evidence within the provided results. Include claims that are stated as fact but cannot be verified from the given sources alone.

Format each item as:
1. <unsupported claim> — appears in [N], not corroborated by other sources

If none are found, write: _No unsupported claims identified._

---

Rules:
- Never invent facts. Only extract what is present in the provided source descriptions.
- Never include your reasoning or any preamble outside the four sections.
- Use source numbers [1]–[N] exactly as numbered in the search results provided to you.
- Keep each atomic claim to one sentence. Split compound claims into separate items.
- Do not repeat the same fact in both Verified Facts and Unsupported Claims.
"#;

/// Build a de-fluffed answer extracting atomic factual claims from search results.
///
/// Calls the configured LLM with a structured extraction prompt. Returns `None`
/// if no LLM is configured or the call fails, causing the dispatch in `mod.rs`
/// to fall back to `llm::build_default_answer`.
pub async fn build_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    // Use up to 10 results for claim extraction — more context yields more claims.
    let context = build_search_context(search_results, 10);

    if context.is_empty() {
        tracing::debug!("defluff: no search context, skipping LLM call");
        return None;
    }

    let user_prompt = format!(
        "Query: {query}\n\n\
        Search results (use these source numbers for citations):\n\
        {context}\n\
        Extract atomic claims from these search results following the required output format.",
        query = query,
        context = context,
    );

    tracing::info!(query = %query, "defluff: calling LLM for claim extraction");

    let date = super::llm::current_date_context();
    let system_prompt_with_date = format!("{} {}", date, SYSTEM_PROMPT);

    let raw = call_llm(
        state,
        &system_prompt_with_date,
        &user_prompt,
        // Low temperature — we want deterministic extraction, not creativity.
        0.1,
        // Allow generous output; claim lists can be long.
        8192,
    )
    .await?;

    // Wrap the LLM output in the standard research answer envelope so the
    // frontend `extractAnswer` function finds the expected structure.
    let mut answer = format!(
        "## De-Fluff Analysis: {query}\n\n\
        Extracted atomic claims from {source_count} sources.\n\n",
        query = query,
        source_count = sources.len(),
    );

    answer.push_str(&raw);
    answer.push_str("\n\n### Sources:\n");
    for (i, s) in sources.iter().enumerate() {
        answer.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
    }

    Some(answer)
}
