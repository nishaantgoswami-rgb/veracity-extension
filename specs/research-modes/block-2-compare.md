# Block 2: Compare Narratives Mode — Framing Analysis

## Overview

Replace the stub in `crates/service/src/research/compare.rs` with a full LLM-powered framing
analysis that identifies how different sources frame the same story differently. Inspired by
Ground News (left/center/right summaries with Bias Insights) and NLP framing analysis research
(word choice and labeling bias detection). The output is a structured markdown document with
four sections: Common Ground, Narrative Frames (2–4 distinct frames extracted from the sources),
What's Missing (coverage blindspots), and Key Language Differences (term divergence across
sources). This is a **single-file change** — only `compare.rs` is modified.

## References

- Stub file: `crates/service/src/research/compare.rs` (block-0 output)
- Module spec: `specs/research-modes/block-0-module-refactor.md` — shows the full module
  structure and how `compare::build_answer()` is called from `mod.rs`
- Shared helpers: `crates/service/src/research/llm.rs` — `call_llm()`, `build_search_context()`
- Types: `crates/service/src/types.rs` — `ResearchSource`
- Core discovery: `crates/core/src/discovery/web_search.rs` — `WebSearchResult` (fields:
  `title: String`, `url: String`, `description: String`)
- LLM helper signature (from `llm.rs`):
  ```rust
  pub async fn call_llm(
      state: &ServiceState,
      system_prompt: &str,
      user_prompt: &str,
      temperature: f32,
      max_tokens: u32,
  ) -> Option<String>

  pub fn build_search_context(
      search_results: &[veracity_core::discovery::WebSearchResult],
      max_results: usize,
  ) -> String
  ```
- Dispatch site (from `mod.rs`) — the caller, do not touch:
  ```rust
  "compare" => {
      match compare::build_answer(state, query, &sources, &search_results).await {
          Some(a) => (a, sources.len()),
          None => llm::build_default_answer(query, &sources, &search_results),
      }
  }
  ```

## Files to Create

None.

## Files to Modify

- `crates/service/src/research/compare.rs` — Replace the stub body with the full framing
  analysis implementation. The function signature stays identical; only the body changes.

## Implementation Details

### 1. Function Signature (unchanged from stub)

The public signature must not change — `mod.rs` calls it as-is:

```rust
pub async fn build_answer(
    state: &crate::state::ServiceState,
    query: &str,
    sources: &[crate::types::ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String>
```

`_state` / `_query` / etc. prefixes from the stub must be removed (or the compiler will warn
about unused-variable suppression on live parameters).

### 2. System Prompt

Define as a `const` at the top of the file, before `build_answer`:

```rust
const COMPARE_SYSTEM_PROMPT: &str = "\
You are a framing analyst for Veracity, a media analysis platform. \
Your job is to compare how different news sources frame the same story. \
You excel at identifying narrative frames, detecting word-choice bias, \
and surfacing what each source emphasizes or omits.\n\
\n\
Given a query and a set of search results (title + description + URL for each source), \
you will produce a structured framing analysis with exactly these four sections:\n\
\n\
## Common Ground\n\
Facts or claims that appear consistently across sources regardless of framing. \
List as bullet points. If sources are too sparse to identify common ground, say so explicitly.\n\
\n\
## Narrative Frames\n\
Identify 2 to 4 distinct narrative frames present in the sources. For each frame:\n\
- Give it a short descriptive label (e.g., 'Economic Threat', 'Civil Liberties Victory')\n\
- Name which sources (by number) hold this frame\n\
- State the key emphasis: what this frame treats as most important\n\
- State what this frame minimizes, downplays, or omits\n\
- Provide 1–2 example phrases or characterizations typical of this frame\n\
\n\
## What's Missing\n\
Angles, stakeholder perspectives, or verifiable facts that none of the sources \
adequately cover. These are the blindspots in the current coverage landscape. \
List as bullet points. If coverage appears comprehensive, say so explicitly.\n\
\n\
## Key Language Differences\n\
Specific terms or labels where sources diverge. Format as a comparison table using markdown:\n\
| Concept | Frame A language | Frame B language |\n\
|---------|-----------------|------------------|\n\
\n\
Rules:\n\
- Use markdown formatting throughout\n\
- Cite sources by their number [1], [2], etc. as provided in the search results\n\
- Be analytical and neutral — do not express a preference for any frame\n\
- If fewer than 3 sources are available, note the limited sample and do your best\n\
- Do not invent sources or facts not present in the search results\
";
```

### 3. User Prompt Construction

Build the user prompt by formatting the search context (up to 10 results) plus the query:

```rust
let context = super::llm::build_search_context(search_results, 10);

let user_prompt = format!(
    "Query: {}\n\nSources:\n{}\n\
Analyze the framing differences across these sources. \
Produce the four-section framing analysis as specified.",
    query, context
);
```

`build_search_context` formats each result as:
```
[N] <title>
    <description>
    URL: <url>

```

This is already sufficient for the LLM to identify source-by-number, domain, and framing cues.

### 4. LLM Call Parameters

- `temperature: 0.4` — slightly higher than the generic research mode (0.3) because framing
  analysis benefits from creative identification of narrative patterns while remaining grounded
- `max_tokens: 16384` — same ceiling as other modes; framing analysis with 4 structured
  sections fits comfortably within this

```rust
let raw = super::llm::call_llm(
    state,
    COMPARE_SYSTEM_PROMPT,
    &user_prompt,
    0.4,
    16384,
).await?;
```

`call_llm` returns `Option<String>`. The `?` operator propagates `None` back to the caller,
which falls through to `build_default_answer`. No additional error handling is needed here.

### 5. Output Wrapping

Wrap the LLM answer in the standard research result header so the frontend's `extractAnswer`
function can locate it, and append a numbered source list:

```rust
let mut output = format!(
    "## Narrative Comparison: {}\n\nAnalyzed {} sources.\n\n{}\n\n",
    query,
    sources.len(),
    raw
);
output.push_str("---\n\n### Sources Analyzed:\n");
for (i, s) in sources.iter().enumerate() {
    output.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
}
Some(output)
```

The `---` rule visually separates the analysis from the source list, matching how other research
modes separate their structured content from citations.

### 6. Complete File

The full replacement for `crates/service/src/research/compare.rs`:

```rust
//! Compare Narratives mode — framing analysis across sources.
//!
//! Identifies how different sources frame the same story. Produces a
//! structured four-section analysis: Common Ground, Narrative Frames,
//! What's Missing, and Key Language Differences.

use crate::state::ServiceState;
use crate::types::ResearchSource;

/// System prompt for the framing analysis LLM call.
const COMPARE_SYSTEM_PROMPT: &str = "\
You are a framing analyst for Veracity, a media analysis platform. \
Your job is to compare how different news sources frame the same story. \
You excel at identifying narrative frames, detecting word-choice bias, \
and surfacing what each source emphasizes or omits.\n\
\n\
Given a query and a set of search results (title + description + URL for each source), \
you will produce a structured framing analysis with exactly these four sections:\n\
\n\
## Common Ground\n\
Facts or claims that appear consistently across sources regardless of framing. \
List as bullet points. If sources are too sparse to identify common ground, say so explicitly.\n\
\n\
## Narrative Frames\n\
Identify 2 to 4 distinct narrative frames present in the sources. For each frame:\n\
- Give it a short descriptive label (e.g., 'Economic Threat', 'Civil Liberties Victory')\n\
- Name which sources (by number) hold this frame\n\
- State the key emphasis: what this frame treats as most important\n\
- State what this frame minimizes, downplays, or omits\n\
- Provide 1–2 example phrases or characterizations typical of this frame\n\
\n\
## What's Missing\n\
Angles, stakeholder perspectives, or verifiable facts that none of the sources \
adequately cover. These are the blindspots in the current coverage landscape. \
List as bullet points. If coverage appears comprehensive, say so explicitly.\n\
\n\
## Key Language Differences\n\
Specific terms or labels where sources diverge. Format as a comparison table using markdown:\n\
| Concept | Frame A language | Frame B language |\n\
|---------|-----------------|------------------|\n\
\n\
Rules:\n\
- Use markdown formatting throughout\n\
- Cite sources by their number [1], [2], etc. as provided in the search results\n\
- Be analytical and neutral — do not express a preference for any frame\n\
- If fewer than 3 sources are available, note the limited sample and do your best\n\
- Do not invent sources or facts not present in the search results\
";

/// Build a narrative comparison answer showing how different sources frame the same story.
///
/// Uses the configured LLM to produce a four-section framing analysis:
/// Common Ground, Narrative Frames (2–4), What's Missing, Key Language Differences.
///
/// Returns `None` if no LLM is configured or the call fails, causing the caller to
/// fall back to `llm::build_default_answer`.
pub async fn build_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    let context = super::llm::build_search_context(search_results, 10);

    let user_prompt = format!(
        "Query: {}\n\nSources:\n{}\n\
Analyze the framing differences across these sources. \
Produce the four-section framing analysis as specified.",
        query, context
    );

    let raw = super::llm::call_llm(
        state,
        COMPARE_SYSTEM_PROMPT,
        &user_prompt,
        0.4,
        16384,
    )
    .await?;

    let mut output = format!(
        "## Narrative Comparison: {}\n\nAnalyzed {} sources.\n\n{}\n\n",
        query,
        sources.len(),
        raw
    );
    output.push_str("---\n\n### Sources Analyzed:\n");
    for (i, s) in sources.iter().enumerate() {
        output.push_str(&format!("{}. [{}]({})\n", i + 1, s.title, s.url));
    }
    Some(output)
}
```

### 7. What Does NOT Change

- `crates/service/src/research/mod.rs` — do not touch; the dispatch is already wired
- `crates/service/src/research/llm.rs` — do not touch; helpers are consumed as-is
- Any other file in the workspace

## Acceptance Criteria

- [ ] `cargo check -p veracity-service` passes with zero warnings on `compare.rs`
- [ ] `compare::build_answer()` no longer returns `None` unconditionally — it calls the LLM
      and only returns `None` when the LLM call itself fails or is unconfigured
- [ ] When LLM returns `None` (no provider configured), the function returns `None` and the
      caller falls back to `build_default_answer` — this is the correct behavior, confirmed
      by the dispatch in `mod.rs`
- [ ] The returned `String` starts with `"## Narrative Comparison: "` followed by the query
- [ ] The returned `String` contains `"### Sources Analyzed:\n"` as the last section header
- [ ] `COMPARE_SYSTEM_PROMPT` is defined as a `const &str`, not a runtime `String`
- [ ] No `unwrap()` or `expect()` in the production path
- [ ] No unused variable warnings (no `_` prefixes on live parameters)
- [ ] `super::llm::build_search_context` is called with `max_results = 10`
- [ ] `super::llm::call_llm` is called with `temperature = 0.4` and `max_tokens = 16384`
- [ ] The four section headers in the system prompt exactly match the spec:
      `## Common Ground`, `## Narrative Frames`, `## What's Missing`, `## Key Language Differences`
- [ ] `cargo check -p veracity-api` passes (no API-level changes, but verify no breakage)

## Dependencies

- **Blocks this depends on:** Block 0 (`specs/research-modes/block-0-module-refactor.md`) —
  the `research/` module directory and `llm.rs` helpers must exist before this block runs
- **This blocks:** nothing directly (compare mode is independent of other research modes)
- **No new crate dependencies** — `veracity_core::discovery::WebSearchResult` is already
  in scope via the existing `Cargo.toml` for `veracity-service`
