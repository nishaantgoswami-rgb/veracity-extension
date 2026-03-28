# Build provider fallback chain and factory

## Bead: Veracity-53tr

## Description

Create the provider selection and fallback logic at engine/src/search/chain.py.

- SearchChain class: takes ordered list of providers, tries each until one succeeds
- Factory function: build_search_chain(config) reads env vars to construct the chain
- Config via VERACITY_SEARCH_PROVIDERS env var (comma-separated, e.g. 'serper,brave,searxng')
- On provider failure (RateLimited, Unavailable), log warning and try next provider
- On AuthFailed (missing API key), skip provider silently at startup
- Expose a module-level get_search_provider() that returns the configured chain

**Files:** engine/src/search/chain.py, engine/src/config.py (add search_providers field)

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
