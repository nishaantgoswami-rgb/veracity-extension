## Review: Search Provider Abstraction

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: engine/src/search/provider.py:99
Problem: The `_search_impl` abstract method returns `list` but should return `list[SearchResult]` for proper type safety. This allows implementations to return incorrect types without type checker warnings.
Fix: Change return type annotation from `list` to `list[SearchResult]` to enforce that implementations must return a list of SearchResult objects.

### Issue 2 (next priority)
File: engine/src/search/__init__.py:27
Problem: The file contains two module-level docstrings - one at the top (lines 1-12) and another redundant docstring at line 27. This is confusing and violates PEP 257 which states there should be only one module docstring.
Fix: Remove the duplicate docstring at line 27 ("Search result types and error models for the search provider abstraction.").

### Issue 3 (minor)
File: engine/src/search/types.py:52
Problem: The `ProviderError.__reduce__` method returns `tuple` without a return type annotation. For consistency and clarity, public methods should include return type hints.
Fix: Add `-> tuple[type, tuple[str, str | None]]` return type annotation to the `__reduce__` method.
