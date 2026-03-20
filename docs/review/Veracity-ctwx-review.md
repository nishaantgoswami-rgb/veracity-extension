## Review: Veracity-ctwx - Search Provider Abstraction

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: engine/src/search/types.py:24
Problem: `ProviderError` is defined as a Pydantic `BaseModel` but is raised as an exception in `searxng.py`. BaseModel does not inherit from `Exception`, so attempting to `raise ProviderError(...)` will fail at runtime with a TypeError.
Fix: Change `ProviderError` to inherit from both `Exception` and `BaseModel` (use `class ProviderError(Exception, BaseModel):`) so it can both be raised as an exception and have Pydantic's validation.

### Issue 2
File: engine/src/search/provider.py:6
Problem: The docstring says `ProviderError` but the import is not shown. The protocol should import and document `ProviderError` as the error type that providers may raise.
Fix: Add `ProviderError` to the imports from `.types` and ensure the protocol clearly documents that providers should raise `ProviderError` or its subtypes.

### Issue 3
File: engine/src/search/__init__.py:19
Problem: The module docstring is placed after imports, which breaks standard Python conventions and may cause ruff/import errors in strict mode.
Fix: Move the module docstring to the top of the file, before the imports.

### Notes on Integration
- SearchWebTool correctly delegates to SearXNGProvider as a thin wrapper
- Call sites in inquiry.py, research.py, researcher_engine.py correctly use SearchWebTool
- Tool registry properly registers SearchWebTool with configuration
- HTTP calls correctly use httpx.AsyncClient with timeouts
- Results correctly map SearXNG response to SearchResult types
- SEARXNG_URL is correctly read from environment variable with fallback default
