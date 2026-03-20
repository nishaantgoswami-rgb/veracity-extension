<<<<<<< HEAD
## Review: search-providers/Veracity-ctwx
=======
## Review: Search Provider Abstraction (SearXNG)
>>>>>>> 3814b74 (chore: auto-resolve rebase conflicts)

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
<<<<<<< HEAD
File: engine/src/search/types.py:21
Problem: `ProviderError` inherits from both `Exception` and `BaseModel`, causing a TypeError at runtime: "multiple bases have instance lay-out conflict". Pydantic v2 does not support this pattern directly.
Fix: Remove `BaseModel` from the inheritance and define fields as class attributes instead. Use `@property` or `@model_validator` for any validation. Alternatively, use a dataclass with a custom `__str__` method, or Pydantic's `@exception` approach.

### Issue 2 (highest priority)
File: engine/src/search/types.py:21
Problem: Even if the layout issue were fixed, the `ProviderError` uses Pydantic v1 syntax (`Field(default=None, ...)` with positional `description=`). Pydantic v2 requires `Field(default=None, description=...)`.
Fix: Use Pydantic v2 field syntax consistently: `Field(default=None, description="...")`.

### Issue 3 (medium priority)
File: engine/src/search/searxng.py:114
Problem: The mapping `r.get("content", "")` for the snippet assumes a flat JSON structure, but SearXNG returns results with nested `content` fields. Additionally, if the response lacks a "results" key, an empty list silently produces zero results.
Fix: Add validation for the response structure and log a warning if results are missing or malformed.

### Issue 4 (low priority)
File: engine/src/search/searxng.py:44
Problem: The default engines list includes "brave" but the spec doesn't mention which engines to use. This could lead to unexpected search behavior or API costs.
Fix: Document the default engines or make them configurable via environment variable.

---

**Summary:** The implementation correctly delegates HTTP logic from `SearchWebTool` to `SearXNGProvider`, uses `httpx` for async requests, respects `max_results`, sets timeouts, reads config from env vars, and catches provider-specific errors. However, the `ProviderError` class has a critical incompatibility with Pydantic v2 that prevents the module from being imported.
=======
File: engine/src/search/provider.py:0
Problem: `BaseSearchProvider` is referenced in `brave.py` and `serper.py` imports and in `__init__.py`, but it is not defined anywhere in `provider.py`. This causes an `ImportError: cannot import name 'BaseSearchProvider' from 'src.search.provider'` when loading the search module.
Fix: Either define `BaseSearchProvider` as a base class in `provider.py` (with common search logic that `_search_impl` would override), or remove the `BaseSearchProvider` inheritance from `brave.py` and `serper.py` so they implement the `SearchProvider` Protocol directly.

### Issue 2
File: engine/src/search/__init__.py:6
Problem: The `__init__.py` imports `BaseSearchProvider` from `.provider`, but since it doesn't exist, importing any symbol from the search package (including `SearXNGProvider`) will fail at runtime.
Fix: Remove the `BaseSearchProvider` import and export from `__init__.py`, or define the class in `provider.py`.

### Issue 3
File: engine/src/search/brave.py:7, engine/src/search/serper.py:7
Problem: Both `brave.py` and `serper.py` inherit from `BaseSearchProvider` and implement `_search_impl()`, but the `SearchProvider` Protocol expects a `search()` method directly. The implementation structure doesn't match the protocol interface.
Fix: If keeping the base class pattern, define `BaseSearchProvider` with a `search()` method that calls `_search_impl()`. Otherwise, change `brave.py` and `serper.py` to implement `search()` directly per the Protocol.

---

## Notes on SearXNGProvider (the spec target)

The `SearXNGProvider` implementation in `searxng.py` is correct:
- ✅ Uses `httpx.AsyncClient` (async HTTP, not blocking)
- ✅ Maps results to `SearchResult` types with url/title/snippet
- ✅ Raises `ProviderError` on failures
- ✅ Reads `SEARXNG_URL` from env var, not hardcoded
- ✅ Respects `max_results` parameter
- ✅ Sets HTTP timeout (default 30s)

The `SearchWebTool` in `search_web.py` is correctly a thin wrapper delegating to the provider.

---

## Summary

The `searxng.py` and `search_web.py` implementations are solid and follow the spec. However, the `brave.py` and `serper.py` files reference a non-existent `BaseSearchProvider`, which breaks module imports entirely. This must be resolved before the search module can be used.
>>>>>>> 3814b74 (chore: auto-resolve rebase conflicts)
