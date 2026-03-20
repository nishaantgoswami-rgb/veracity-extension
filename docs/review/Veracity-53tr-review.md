## Review: Search Provider Abstraction (chain.py)

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: engine/src/search/chain.py
Problem: The core file specified in the bead does not exist. The SearchChain class, build_search_chain factory, and get_search_provider() function are completely missing. All providers (Brave, Serper, SearXNG) are implemented but cannot be used as a chain because there is no fallback logic.
Fix: Create engine/src/search/chain.py with SearchChain class that takes ordered list of providers, tries each until one succeeds, catches RateLimited and Unavailable to fallback, and skips providers silently on AuthFailed.

### Issue 2 (next priority)
File: engine/src/config.py
Problem: The VERACITY_SEARCH_PROVIDERS config field is not present in the Settings class as specified in the bead.
Fix: Add `search_providers: str = ""` field to the Settings class (or equivalent) to read from VERACITY_SEARCH_PROVIDERS environment variable.

### Issue 3 (next priority)
File: engine/src/config.py
Problem: The search providers are not integrated into the Settings/config system. There is no way to configure which providers to use or their order.
Fix: Implement provider configuration that reads from VERACITY_SEARCH_PROVIDERS env var (comma-separated list like 'serper,brave,searxng') and validates provider names.

### Issue 4 (next priority)
File: engine/src/orchestrator/tools/search_web.py
Problem: The existing SearchWebTool still uses direct SearXNG calls instead of the new provider abstraction. The spec states it should become a thin wrapper around the search chain.
Fix: Refactor SearchWebTool to use get_search_provider() from the new chain module instead of hardcoded SearXNG URL.

### Issue 5 (next priority)
File: engine/src/orchestrator/inquiry.py, engine/src/orchestrator/research.py, engine/src/agents/source_hunter.py
Problem: All call sites still use SearchWebTool directly with hardcoded SearXNG URLs. They need to be updated to use the provider abstraction.
Fix: Update call sites to use get_search_provider() from the search chain module for provider-agnostic search.

---

## Additional Notes

The individual provider implementations (brave.py, serper.py, searxng.py) appear well-implemented:
- ✅ Use httpx for async HTTP calls (not requests)
- ✅ Set HTTP timeouts (30s)
- ✅ Proper error handling with ProviderError subtypes (RateLimited, AuthFailed, Unavailable)
- ✅ API keys read from environment variables, not hardcoded
- ✅ Results mapped to SearchResult types (url, title, snippet)
- ✅ SearchProvider protocol correctly implemented

The missing chain.py is the blocking issue. Without it, the provider abstraction cannot function as specified.
