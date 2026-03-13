//! Primary source research mode — SIFT source-chain analysis.
//!
//! Applies the SIFT method (Stop, Investigate, Find better coverage, Trace)
//! to identify primary sources, map claim provenance chains, surface
//! unverified claims, and recommend concrete follow-up investigative steps.

use crate::state::ServiceState;
use crate::types::ResearchSource;

/// Build a SIFT-based primary source analysis using the configured LLM.
///
/// Constructs a rich prompt that includes:
/// - Search result text and URLs (via `build_search_context`)
/// - Per-source metadata: provenance score, provenance label, is_primary flag
///
/// The LLM is asked to produce four structured sections:
/// 1. Primary Sources Found
/// 2. Source Chain Analysis
/// 3. Unverified Claims
/// 4. Recommended Next Steps
///
/// On success the LLM answer is prepended with the SIFT header and the
/// provenance-sorted source table from `build_template_answer()` is appended.
///
/// Returns `None` if no LLM is configured or the call fails, which causes
/// `mod.rs` to fall back to `build_template_answer()`.
pub async fn build_answer(
    state: &ServiceState,
    query: &str,
    sources: &[ResearchSource],
    search_results: &[veracity_core::discovery::WebSearchResult],
) -> Option<String> {
    use super::llm::{build_search_context, call_llm};

    // ── System prompt ──────────────────────────────────────────────────────
    // Instructs the LLM to act as a primary-source investigator using SIFT.
    // Keeps the model focused on traceable provenance rather than summarising
    // the content of the articles.
    let date = super::llm::current_date_context();
    let system_prompt = format!("{} {}", date, "\
You are a primary-source investigator for Veracity, a fact-checking and source-analysis platform. \
Your job is to apply the SIFT method (Stop, Investigate the source, Find better coverage, Trace \
claims to their origin) to a set of web search results.

For each search result you will receive:
- A numbered snippet with title, description, and URL
- A metadata block showing the source's provenance score (0–100), provenance label, \
and whether it has been pre-classified as a primary source

Your output MUST contain exactly these four markdown sections in order:

### Primary Sources Found
List every result whose URL directly points to an original document: \
government publications (.gov), academic papers (.edu, arxiv.org, pubmed, ncbi.nlm.nih.gov), \
court filings, official statistics, PDFs on authoritative domains, or GitHub repositories \
containing raw data. For each, state what the document contains and why it is primary. \
If no primary sources are present write \"None identified in these results.\".

### Source Chain Analysis
For each significant factual claim found across the results, produce one row of a markdown table:

| Claim | Reported By | Traces To |
|-------|-------------|-----------|

- **Claim**: the specific factual assertion (not an opinion)
- **Reported By**: title and citation number [N] of the secondary source making the claim
- **Traces To**: title and citation number [N] of the primary source (or \"Untraced\" if unknown)

Aim for 3–6 rows. Omit opinions, predictions, and meta-commentary.

### Unverified Claims
Bullet-list every significant claim found in the results that cannot be traced to any \
primary source in this result set. Be specific: quote or closely paraphrase the claim \
and state which result it came from [N].

### Recommended Next Steps
Provide 3–5 concrete, actionable steps to find primary sources for the unverified claims above. \
Suggestions may include specific government databases (e.g. data.gov, regulations.gov, \
PACER for court records), academic repositories (PubMed, arXiv, SSRN), archive.org, \
FOIA portals (FOIA.gov, MuckRock), or specific agency report pages. \
Do NOT suggest generic web searches.

Use markdown formatting throughout. Cite sources by their number [N] from the search results. \
Do not add any text outside these four sections.");

    // ── Build source-metadata block ────────────────────────────────────────
    // Appended to the search context so the LLM can cross-reference the
    // pre-computed provenance scores with the snippet text.
    let mut metadata_block = String::from("Source metadata (indexed to search results above):\n\n");
    metadata_block.push_str("| # | Provenance Score | Label | Pre-classified Primary |\n");
    metadata_block.push_str("|---|-----------------|-------|------------------------|\n");
    for (i, s) in sources.iter().enumerate() {
        metadata_block.push_str(&format!(
            "| {} | {} | {} | {} |\n",
            i + 1,
            s.provenance_score,
            s.provenance_label,
            if s.is_primary { "Yes" } else { "No" },
        ));
    }

    // ── User prompt ────────────────────────────────────────────────────────
    let search_context = build_search_context(search_results, 10);
    let user_prompt = format!(
        "Research query: {}\n\n\
Search results:\n{}\n\
{}\n\
Apply the SIFT method and produce the four required sections.",
        query, search_context, metadata_block
    );

    // ── LLM call ──────────────────────────────────────────────────────────
    // temperature=0.2 for reproducible, citation-accurate output.
    // max_tokens=4096 — four focused sections fit comfortably.
    let llm_answer = call_llm(state, &system_prompt, &user_prompt, 0.2, 4096).await?;

    // ── Compose final answer ───────────────────────────────────────────────
    // Header + LLM sections + provenance-sorted source table (reuses the
    // template builder's rendering logic without duplicating it).
    let (template_tail, _) = build_template_answer(query, sources);

    // The template answer already begins with "## Primary Source Research: …"
    // We replace that header with our richer SIFT header and insert the LLM
    // body between the header and the source table.
    //
    // Strategy: strip the first line of template_tail (the "## Primary Source
    // Research" heading) and everything up to the first "### Primary Sources:"
    // or "### Secondary Sources:" section, then append those source lists at
    // the end of our LLM output.
    let source_table = extract_source_table(&template_tail);

    let mut answer = format!(
        "## Primary Source Research (SIFT Analysis): {}\n\n\
Found {} sources, {} pre-classified as primary.\n\n\
{}\n\n\
---\n\n\
{}",
        query,
        sources.len(),
        sources.iter().filter(|s| s.is_primary).count(),
        llm_answer,
        source_table,
    );

    // Ensure the answer ends with a newline.
    if !answer.ends_with('\n') {
        answer.push('\n');
    }

    Some(answer)
}

// ── Internal helper ────────────────────────────────────────────────────────

/// Extract the "### Primary Sources:" and "### Secondary Sources:" markdown
/// sections from `build_template_answer()` output so they can be appended to
/// the LLM answer.
///
/// Finds the first occurrence of "### Primary Sources:" or
/// "### Secondary Sources:" and returns everything from that point onward.
/// Returns a generic fallback string if neither heading is found.
fn extract_source_table(template: &str) -> &str {
    // Look for the primary-sources heading first, then secondary.
    if let Some(pos) = template.find("### Primary Sources:") {
        return &template[pos..];
    }
    if let Some(pos) = template.find("### Secondary Sources:") {
        return &template[pos..];
    }
    // Neither section present (all sources are unclassified); return from
    // the first "###" heading so we at least get something useful.
    if let Some(pos) = template.find("###") {
        return &template[pos..];
    }
    "No source table available."
}

// ── Fallback (unchanged from block-0) ─────────────────────────────────────

/// Template-based primary source answer (fallback when no LLM is available).
///
/// Sorts sources by provenance score descending, separates into primary /
/// secondary groups, and renders a simple markdown list. Called by `mod.rs`
/// when `build_answer()` returns `None`.
pub fn build_template_answer(query: &str, sources: &[ResearchSource]) -> (String, usize) {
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
