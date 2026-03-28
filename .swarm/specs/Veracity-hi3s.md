# Add search result caching layer

## Bead: Veracity-hi3s

## Description

Add TTL-based cache to reduce duplicate search queries and API costs.

- Cache keyed on (query_normalized, max_results) — normalize = lowercase + strip
- Default TTL: 5 minutes (configurable via VERACITY_SEARCH_CACHE_TTL_SECONDS)
- In-memory dict with expiry timestamps (no external dependency)
- Cache sits in SearchChain — wraps provider calls transparently
- Cache hit logs at DEBUG level, cache miss proceeds to provider chain
- Max cache size: 1000 entries with LRU eviction

**Files:** engine/src/search/cache.py, engine/src/search/chain.py (integrate)

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
