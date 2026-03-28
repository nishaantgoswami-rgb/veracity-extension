# Implement SearXNG search provider

## Bead: Veracity-ctwx

## Description

Refactor existing SearchWebTool (engine/src/orchestrator/tools/search_web.py) into a SearchProvider implementation at engine/src/search/searxng.py.

- Move HTTP logic from SearchWebTool.execute() into SearXNGProvider.search()
- Configure via SEARXNG_URL env var (default: http://searxng:8080)
- Map SearXNG JSON response to SearchResult types
- Handle SearXNG-specific errors (upstream blocked, timeout)
- Keep SearchWebTool as a thin wrapper that delegates to the provider

**Files:** engine/src/search/searxng.py, engine/src/orchestrator/tools/search_web.py (update)

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
