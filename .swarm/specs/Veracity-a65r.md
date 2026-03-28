# Wire search abstraction into all call sites

## Bead: Veracity-a65r

## Description

Replace all direct SearchWebTool/SearXNG usage with the new search provider chain.

Call sites to update:
1. engine/src/orchestrator/inquiry.py — run_inquiry() creates SearchWebTool directly
2. engine/src/orchestrator/research.py — _research_claim() imports SearchWebTool
3. engine/src/agents/source_hunter.py — uses SearchWebTool with SearchWebInput
4. engine/src/orchestrator/tools/search_web.py — SearchWebTool.execute() should delegate to the provider chain

Approach: SearchWebTool becomes a thin wrapper around get_search_provider(). Callers that use SearchWebTool directly (inquiry.py, research.py) can either keep using it or call the chain directly. The SearchWebInput/SearchWebOutput types stay as the tool interface — internally they delegate.

**Files:** engine/src/orchestrator/tools/search_web.py, engine/src/orchestrator/inquiry.py, engine/src/orchestrator/research.py, engine/src/agents/source_hunter.py

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
