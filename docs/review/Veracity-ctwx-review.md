## Review: search-providers/Veracity-ctwx

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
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
