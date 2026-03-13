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

    let date = super::llm::current_date_context();
    let system_prompt_with_date = format!("{} {}", date, COMPARE_SYSTEM_PROMPT);

    let raw = super::llm::call_llm(state, &system_prompt_with_date, &user_prompt, 0.4, 16384).await?;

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
