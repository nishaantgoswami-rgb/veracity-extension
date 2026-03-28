# Implement Serper.dev search provider

## Bead: Veracity-ex7w

## Description

Create Serper.dev provider at engine/src/search/serper.py.

API: POST https://google.serper.dev/search with JSON body {q, num, gl, hl}. Auth via X-API-KEY header.

- Implement SearchProvider protocol
- Configure via SERPER_API_KEY env var
- Map Serper organic results to SearchResult types (url, title, snippet from organic[].link/title/snippet)
- Handle rate limits, auth errors, empty results
- Respect num parameter for max_results

**Reference:** https://serper.dev/docs
**Files:** engine/src/search/serper.py

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
