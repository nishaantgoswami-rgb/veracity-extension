# Block 1: De-Fluff Mode — Atomic Claim Extraction

## Overview

Replace the stub `defluff::build_answer()` in `crates/service/src/research/defluff.rs` with a
full LLM-driven implementation that extracts verifiable factual claims from search results and
separates them from opinion, rhetoric, and emotional language. The output is a structured
Markdown report with four labelled sections: Verified Facts, Opinion & Analysis, Rhetorical
Flags, and Unsupported Claims. This mode is inspired by Full Fact AI atomic claim extraction
and Microsoft Claimify.

This spec is written assuming **block-0** (the module refactor) has already been completed.
`crates/service/src/research/` exists as a module directory with `mod.rs`, `llm.rs`, and the
stub `defluff.rs`. This block modifies only `defluff.rs`.

## References

- Block-0 spec: `specs/research-modes/block-0-module-refactor.md`
- LLM helpers: `crates/service/src/research/llm.rs` — `call_llm()`, `build_search_context()`
- Service state: `crates/service/src/state.rs` — `ServiceState`
- Types: `crates/service/src/types.rs` — `ResearchSource`
- Discovery types: `crates/core/src/discovery/web_search.rs` — `WebSearchResult { title, url, description, category }`
- Dispatch in `mod.rs` (already wired — do not touch):
  ```rust
  "defluff" => {
      match defluff::build_answer(state, query, &sources, &search_results).await {
          Some(a) => (a, sources.len()),
          None => llm::build_default_answer(query, &sources, &search_results),
      }
  }
  ```

## Files to Create

None.

## Files to Modify

```
crates/service/src/research/defluff.rs   — replace stub with full implementation
```

## Implementation Details

### `defluff.rs` — Complete Replacement

Replace the entire contents of `crates/service/src/research/defluff.rs` with the following.
Do not change any other file.

```rust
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
const SYSTEM_PROMPT: &str = "\
You are a fact-checking analyst for Veracity, a source-analysis platform. \
Your task is to perform atomic claim extraction on a set of search results \
for a given query.

Your output MUST follow this exact structure with these exact Markdown headings. \
Do not add any text before the first heading or after the last section.

## Verified Facts

A numbered list of discrete, verifiable factual claims found across the sources. \
Each claim must be:
- A single atomic statement (one fact per line)
- Cited with source numbers in brackets, e.g. [1] or [1][3]
- Worded neutrally without editorial framing
- Concretely verifiable in principle (names, dates, quantities, events, policies)

Format each item as:
1. <factual claim> [N]

If no verifiable facts are present in the sources, write: _No verifiable facts found in sources._

## Opinion & Analysis

A bulleted list of subjective interpretations, editorial commentary, expert opinions, \
and analytical conclusions found in the sources. Label the type of each item in bold.

Format each item as:
- **[Opinion | Analysis | Expert view | Prediction]** <content> [N]

If none are present, write: _No opinion or analysis detected._

## Rhetorical Flags

A bulleted list of rhetorical devices, loaded language, and logical fallacies detected \
in the source descriptions. For each flag, name the technique and quote the phrase.

Techniques to detect (non-exhaustive):
- Loaded language / emotionally charged wording
- Weasel words ("some say", "many believe", "experts warn")
- False dichotomy (presenting only two options)
- Appeal to fear or urgency
- Vague quantifiers ("massive", "tiny", "overwhelming")
- Unattributed attribution ("sources say", "insiders report")

Format each item as:
- **[Technique]**: \"<quoted phrase>\" — [N]

If none are detected, write: _No rhetorical flags detected._

## Unsupported Claims

A numbered list of assertions made in the sources that lack corroborating evidence \
within the provided results. Include claims that are stated as fact but cannot be \
verified from the given sources alone.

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
";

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

    let raw = call_llm(
        state,
        SYSTEM_PROMPT,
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
```

### Why these specific design choices

**Temperature 0.1** — Claim extraction is a deterministic classification task. Low temperature
minimises hallucinated claims while still allowing the model to rephrase awkward source text.

**max_tokens 8192** — With 10 sources, each producing 3–8 claims across 4 sections, outputs
routinely exceed 2 000 tokens. 8 192 provides headroom without burning quota.

**`build_search_context(search_results, 10)`** — The `build_search_context` helper in `llm.rs`
formats results as `[N] Title\n    Description\n    URL:\n\n`. Using 10 results (instead of 8
used by the generic mode) gives the extraction model more material to work from. Claim quality
degrades sharply below ~5 sources.

**`context.is_empty()` early return** — If the search step returned zero results, there is
nothing to extract and calling the LLM would produce a vacuous output. Return `None` to fall
back to `build_default_answer` (which will display a useful "no sources found" message).

**The `SYSTEM_PROMPT` constant** — Externalising the prompt as a named constant (rather than
embedding it inline) lets reviewers audit it independently of the function logic and makes
prompt iteration a one-line diff.

**Output envelope** — All research modes wrap their LLM output in a `## <Mode>: <query>` header
followed by a `### Sources:` list. The defluff mode follows this convention. The frontend
`extractAnswer` parser expects the `### Sources:` section as a terminator.

## Acceptance Criteria

- [ ] `cargo check -p veracity-service` passes with the new `defluff.rs`
- [ ] `cargo check` (workspace) passes
- [ ] Calling `build_answer` with a non-empty `search_results` slice and a configured LLM
  returns `Some(answer)` where `answer` contains all four section headings:
  `## Verified Facts`, `## Opinion & Analysis`, `## Rhetorical Flags`,
  `## Unsupported Claims`
- [ ] The returned `answer` starts with `## De-Fluff Analysis:` and ends with `### Sources:`
  followed by a numbered source list
- [ ] Calling `build_answer` with an empty `search_results` slice returns `None` (no LLM call
  is made)
- [ ] When no LLM is configured (`state.settings` has empty `llm_model`), `build_answer`
  returns `None` (falls through to `build_default_answer` in `mod.rs`)
- [ ] No `unwrap()` or `expect()` in production paths
- [ ] Doc comment on the module (`//!`) and on `build_answer` and `SYSTEM_PROMPT`
- [ ] `SYSTEM_PROMPT` is a `const &str`, not a runtime `String`

## Dependencies

- Blocks this depends on: **block-0** (module refactor — `research/` directory must exist
  with `llm.rs` providing `call_llm` and `build_search_context`)
- Crates needed: none (all dependencies already present in `veracity-service`)
- This blocks: none (defluff mode falls back gracefully; other modes are unaffected)
