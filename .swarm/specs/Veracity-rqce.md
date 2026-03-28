# Define SearchProvider protocol and result types

## Bead: Veracity-rqce

## Description

Create engine/src/search/ package with:
- SearchProvider protocol (async search(query, max_results) -> SearchResults)
- SearchResult model (url, title, snippet)
- SearchResults model (results list, query echo, provider name)
- ProviderError exception hierarchy (RateLimited, AuthFailed, Unavailable)

The protocol must match the existing SearchWebOutput shape so migration is seamless. All providers implement this single interface.

**Files:** engine/src/search/__init__.py, engine/src/search/types.py, engine/src/search/provider.py

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
