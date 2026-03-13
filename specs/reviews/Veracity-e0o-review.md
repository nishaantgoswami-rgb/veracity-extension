## Status: PASS

### Acceptance Criteria
- [x] All existing data-gathering logic is preserved verbatim (topic search, article search, subscription search, `corpus_sources` building, `gap_analysis` population)
- [x] When `synthesize_cross_reference` returns `Some(answer)`, the function returns that answer and skips the template
- [x] When `synthesize_cross_reference` returns `None` (LLM unavailable, empty response, or call error), the function returns the original template answer unchanged
- [x] LLM synthesis is skipped (returns `None` immediately) when both `corpus_context` and `web_context` are empty
- [x] The synthesized answer contains the header `## Corpus Research: {query}\n\nCombined from your library and the web.`
- [x] The synthesized answer appends labelled source lists (`[C1]…`, `[W1]…`) after the LLM output
- [x] The LLM is called with `temperature: 0.3`, `max_tokens: 16384`
- [x] The function signature is unchanged
- [x] `total` returned as the `usize` is `sources.len() + corpus_sources.len()` (unchanged)
- [x] No `unwrap()` or `expect()` in production paths
- [x] `cargo check -p veracity-service` passes

### Issues Found
None. The implementation matches the spec exactly.

### Cargo Check
- veracity-service: **PASS**
- veracity-api: **PASS** (3 pre-existing warnings, no errors)
