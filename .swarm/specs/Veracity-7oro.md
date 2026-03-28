# Implement Brave Search provider

## Bead: Veracity-7oro

## Description

Create Brave Search provider at engine/src/search/brave.py.

API: GET https://api.search.brave.com/res/v1/web/search?q=query. Auth via X-Subscription-Token header.

- Implement SearchProvider protocol
- Configure via BRAVE_SEARCH_API_KEY env var
- Map Brave web.results[] to SearchResult types
- Handle rate limits (429), auth errors (401)

**Reference:** https://brave.com/search/api/
**Files:** engine/src/search/brave.py

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
