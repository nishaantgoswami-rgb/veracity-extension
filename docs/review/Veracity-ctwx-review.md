## Review: Search Provider Abstraction (SearXNG)

### Status: PASS

### Summary

All critical issues from the previous review have been resolved:

1. **`ProviderError`** now inherits from `Exception` only (not `BaseModel`), fixing the Pydantic v2 incompatibility.

2. **`BaseSearchProvider`** is now defined in `provider.py` and is properly used by `brave.py` and `serper.py`.

3. **SearXNG response validation** includes proper warnings for malformed responses.

### Verification Checklist

#### SearXNGProvider (searxng.py) - SPEC TARGET
- ✅ Uses `httpx.AsyncClient` (async, not blocking)
- ✅ Maps results to `SearchResult` with url/title/snippet fields
- ✅ Raises `ProviderError` on failures with proper exception chaining
- ✅ Reads `SEARXNG_URL` from env var (default: http://searxng:8080)
- ✅ Respects `max_results` parameter
- ✅ Sets HTTP timeout (default 30s)
- ✅ Validates response structure with logging for edge cases

#### Base Classes (provider.py)
- ✅ `SearchProvider` Protocol correctly defined with `name` property and `search()` method
- ✅ `BaseSearchProvider` abstract base class provides common `search()` implementation

#### Types (types.py)
- ✅ `SearchResult` and `SearchResults` are proper Pydantic v2 models
- ✅ `ProviderError` inherits from `Exception` only (no layout conflict)
- ✅ Error subtypes (`RateLimited`, `AuthFailed`, `Unavailable`) properly defined

#### Integration
- ✅ `SearchWebTool` is a thin wrapper delegating to `SearXNGProvider`
- ✅ All call sites (`inquiry.py`, `research.py`, `source_hunter.py`) use correct interface
- ✅ All providers implement `SearchProvider` protocol

#### Code Quality
- ✅ All files pass `ruff check` with zero errors
- ✅ All files properly formatted
- ✅ Type hints on public functions
- ✅ Docstrings with Args/Returns/Raises

### Files Reviewed

| File | Status |
|------|--------|
| `engine/src/search/types.py` | ✅ PASS |
| `engine/src/search/provider.py` | ✅ PASS |
| `engine/src/search/searxng.py` | ✅ PASS |
| `engine/src/search/brave.py` | ✅ PASS |
| `engine/src/search/serper.py` | ✅ PASS |
| `engine/src/search/__init__.py` | ✅ PASS |
| `engine/src/orchestrator/tools/search_web.py` | ✅ PASS |
