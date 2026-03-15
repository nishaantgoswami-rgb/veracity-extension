# Task 5: Research Mode -- Claim Decomposition + Parallel Evidence Pipeline

## Overview

When a user escalates an inquiry to Research mode, a structured research pipeline runs: classify the query, decompose it into checkable claims, research each claim in parallel (finding evidence FOR and AGAINST), cross-reference with existing workspace knowledge, and produce a structured analysis that updates the workspace's knowledge graph.

This is a **one-shot pipeline** (unlike Investigation mode's continuous loop). It runs once per user query within a research workspace, producing structured results.

## Dependencies

- Task 1 (rename to inquiries)
- Task 4 (workspace data model -- the KG types)
- Task 2 (inquiry fast path -- for understanding the SSE pattern)

## Architecture

```
User query in Research workspace
    |
    v
[Classify] -- What kind of question is this?
    |
    v
[Decompose] -- Break into 2-4 checkable claims
    |
    v
[Parallel Research] -- For each claim:
    |   +-- Search FOR evidence
    |   +-- Search AGAINST evidence
    |   +-- Evaluate source reliability
    |
    v
[Cross-reference] -- Compare with existing workspace KG
    |
    v
[Synthesize] -- Verdict per claim, updated working model
    |
    v
Update workspace knowledge graph
```

## Backend Changes (Python Engine)

### New endpoint: `POST /api/v1/research`

**File to create:** `engine/src/api/research.py`

```python
from fastapi import APIRouter
from fastapi.responses import StreamingResponse
from pydantic import BaseModel

router = APIRouter()

class ResearchRequest(BaseModel):
    query: str
    workspace_id: str | None = None
    existing_claims: list[dict] | None = None  # Claims from workspace KG
    user_id: str | None = None
    language: str = "en"

@router.post("/research")
async def research(request: ResearchRequest):
    """Research pipeline: decompose, parallel evidence, cross-reference, synthesize."""
    from ..orchestrator.research import run_research_pipeline
    return StreamingResponse(
        run_research_pipeline(request),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )
```

### Research pipeline orchestrator

**File to create:** `engine/src/orchestrator/research.py`

This is a **state machine**, not an LLM agent. It wires together LLM calls and search tools in a fixed pipeline. Follow the same pattern as `InvestigationRunner` in `engine/src/orchestrator/investigation.py`.

```python
"""Research pipeline -- structured claim analysis with parallel evidence gathering."""
import asyncio
import json
import logging
import time
import uuid
from collections.abc import AsyncGenerator
from litellm import acompletion
from ..config import settings

logger = logging.getLogger(__name__)

async def run_research_pipeline(request) -> AsyncGenerator[str, None]:
    """Run the research pipeline, yielding SSE events."""
    research_id = f"res_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    yield _sse("research_start", {"research_id": research_id, "query": request.query})

    # ── Step 1: Classify ──
    query_type, context = await _classify_query(request.query)
    yield _sse("query_classified", {"type": query_type, "context": context})

    # ── Step 2: Decompose into claims ──
    claims = await _decompose_claims(request.query, query_type)
    yield _sse("claims_identified", {
        "count": len(claims),
        "claims": [{"id": c["id"], "text": c["text"]} for c in claims],
    })

    # ── Step 3: Parallel evidence gathering ──
    evidence_tasks = []
    for claim in claims:
        evidence_tasks.append(_research_claim(claim, request.language))

    results = await asyncio.gather(*evidence_tasks, return_exceptions=True)

    all_evidence = []
    all_sources = []
    for i, result in enumerate(results):
        if isinstance(result, Exception):
            logger.error("Research failed for claim %s: %s", claims[i]["id"], result)
            continue

        claim_evidence, claim_sources = result
        all_evidence.extend(claim_evidence)
        all_sources.extend(claim_sources)

        yield _sse("evidence_found", {
            "claim_id": claims[i]["id"],
            "claim_text": claims[i]["text"],
            "evidence_for": [e for e in claim_evidence if claims[i]["id"] in e.get("supports", [])],
            "evidence_against": [e for e in claim_evidence if claims[i]["id"] in e.get("refutes", [])],
            "sources": claim_sources,
        })

    # ── Step 4: Cross-reference with existing KG ──
    cross_refs = []
    if request.existing_claims:
        cross_refs = await _cross_reference(claims, all_evidence, request.existing_claims)
        yield _sse("cross_reference", {"connections": cross_refs})

    # ── Step 5: Synthesize verdicts ──
    verdicts = await _synthesize_verdicts(claims, all_evidence, all_sources, cross_refs)
    yield _sse("verdicts", {"verdicts": verdicts})

    # ── Final: complete ──
    yield _sse("research_complete", {
        "research_id": research_id,
        "claims": verdicts,
        "evidence": all_evidence,
        "sources": all_sources,
        "connections": cross_refs,
    })


def _sse(event: str, data: dict) -> str:
    return f"event: {event}\ndata: {json.dumps(data)}\n\n"
```

### Pipeline step implementations

Each step is an LLM call with structured output:

#### `_classify_query(query: str) -> tuple[str, str]`

Uses FAST_MODEL. System prompt asks it to classify the query as one of:
- `factual` -- verifiable fact claim
- `comparative` -- comparing two things
- `causal` -- cause-effect relationship
- `predictive` -- about future outcomes
- `opinion` -- subjective (still researchable)
- `complex` -- multi-part, needs decomposition

Returns `(query_type, context_summary)`.

#### `_decompose_claims(query: str, query_type: str) -> list[dict]`

Uses STRONG_MODEL. Decomposes the query into 2-4 individually checkable claims. Each claim should be:
- Specific and falsifiable
- Independent (can be checked without the others)
- Collectively covering the original query

Returns list of `{"id": str, "text": str, "search_queries": [str, str]}` -- includes suggested search queries for evidence gathering.

#### `_research_claim(claim: dict, language: str) -> tuple[list, list]`

Uses FAST_MODEL + SearXNG. For each claim:
1. Search for SUPPORTING evidence (2-3 searches)
2. Search for CONTRADICTING evidence (1-2 searches with negation/alternative framing)
3. Evaluate each source's reliability
4. Return `(evidence_list, source_list)`

This is where parallelism happens -- all claims are researched concurrently via `asyncio.gather`.

**Reuse existing search tools.** The investigation engine has SearXNG search tools at `engine/src/orchestrator/tools/`. Import and reuse them.

#### `_cross_reference(new_claims, evidence, existing_claims) -> list[dict]`

Uses STRONG_MODEL. Compares new findings with existing workspace claims to find:
- Contradictions between new and existing claims
- Supporting evidence for existing claims
- Related claims that should be connected

Returns list of connections: `{"from_id": str, "to_id": str, "type": "supports"|"contradicts"|"related", "reason": str}`.

#### `_synthesize_verdicts(claims, evidence, sources, cross_refs) -> list[dict]`

Uses STRONG_MODEL. For each claim, produces a verdict:
```python
{
    "claim_id": str,
    "text": str,
    "verdict": "confirmed" | "refuted" | "contested" | "unverifiable" | "pending",
    "confidence": float,  # 0-1
    "summary": str,  # one-paragraph explanation
    "evidence_for_count": int,
    "evidence_against_count": int,
}
```

### Register the router

**File to modify:** `engine/src/api/__init__.py`

```python
from .research import router as research_router
router.include_router(research_router)
```

## Rust API Changes

### Proxy the research endpoint

**File to modify:** `crates/api/src/routes/api/mod.rs` or `crates/api/src/routes/api/investigate.rs`

```rust
.route("/research", post(research_handler))
```

Follow the same SSE proxy pattern as the inquiry endpoint (task 2).

## Frontend Changes

### New API function

**File to create:** `crates/desktop/ui/src/lib/api/research.ts`

```typescript
import { getAccessToken } from '../stores/auth';
import type { Claim, Evidence, Source, Connection } from '../types/workspace';

const API_BASE = '/api';

export interface ResearchStreamCallbacks {
  onStart?: (researchId: string) => void;
  onQueryClassified?: (type: string, context: string) => void;
  onClaimsIdentified?: (claims: Array<{ id: string; text: string }>) => void;
  onEvidenceFound?: (data: {
    claim_id: string;
    claim_text: string;
    evidence_for: Evidence[];
    evidence_against: Evidence[];
    sources: Source[];
  }) => void;
  onCrossReference?: (connections: Connection[]) => void;
  onVerdicts?: (verdicts: Array<{
    claim_id: string;
    text: string;
    verdict: string;
    confidence: number;
    summary: string;
  }>) => void;
  onComplete?: (data: {
    claims: Claim[];
    evidence: Evidence[];
    sources: Source[];
    connections: Connection[];
  }) => void;
  onError?: (message: string) => void;
}

export function streamResearch(
  query: string,
  workspaceId: string | null,
  existingClaims: Claim[],
  callbacks: ResearchStreamCallbacks,
): { abort: () => void; done: Promise<void> } {
  // Same SSE streaming pattern as inquiry.ts and investigation.ts
  // POST to /api/research with { query, workspace_id, existing_claims }
  // Parse SSE events and dispatch to callbacks
  // ...
}
```

### Research workspace view component

**File to create:** `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`

This component renders when a research workspace is selected in the sidebar.

Layout:
```
+-----------------------------------------------+
| Workspace Title                    [Focus]     |
+-----------------------------------------------+
| Working Model Summary                          |
| Confidence: 0.72  Stability: stabilizing       |
| Gaps: [gap1] [gap2]                            |
+-----------------------------------------------+
|                                                |
| Claims                                         |
| +--------------------------------------------+ |
| | Claim 1                          CONFIRMED | |
| | Evidence: 3 for, 1 against                 | |
| | [expand to see evidence details]           | |
| +--------------------------------------------+ |
| | Claim 2                          CONTESTED | |
| | Evidence: 2 for, 2 against                 | |
| +--------------------------------------------+ |
|                                                |
| Sources (12)                                   |
| reuters.com (reliability: 0.92)                |
| bbc.co.uk (reliability: 0.88)                  |
|                                                |
+-----------------------------------------------+
| [Ask a question in this workspace...]          |
+-----------------------------------------------+
```

Key UI elements:
- **Working model card**: Shows current confidence, stability, and gaps
- **Claims list**: Each claim shows verdict badge (color-coded), evidence count, expandable detail
- **Evidence panel** (expanded): Lists evidence for/against with source attribution
- **Sources list**: All sources with reliability score
- **Input bar**: Same as inquiry input, but queries go through the research pipeline
- **Verdict badges**: Same color scheme as depth badges in the existing codebase:
  - `confirmed` -> green (`var(--accent-success)`)
  - `refuted` -> red (`var(--accent-danger)`)
  - `contested` -> yellow (`var(--accent-warning)`)
  - `unverifiable` -> gray (`var(--text-muted)`)
  - `pending` -> blue (`var(--accent-primary)`)

### Update sidebar integration

When task 3's sidebar shows research workspaces, clicking one should navigate to `ResearchWorkspaceView`. Update the routing in `InvestigationWorkspace.svelte`:

```svelte
{#if selectedType === 'research'}
  <ResearchWorkspaceView workspaceId={selectedId} />
{/if}
```

### Update workspace store on research completion

When `onComplete` fires from the research stream, update the workspace:

```typescript
// In the component that orchestrates the research call
callbacks.onComplete = (data) => {
  workspaceStore.updateKnowledgeGraph(workspaceId, {
    claims: data.claims,
    evidence: data.evidence,
    sources: data.sources,
    connections: data.connections,
  });
  workspaceStore.updateWorkingModel(workspaceId, {
    confidence: averageConfidence(data.claims),
    stability: computeStability(data.claims),
    gaps: extractGaps(data.claims),
  });
};
```

## SSE Event Schema

| Event | Data | Description |
|---|---|---|
| `research_start` | `{ research_id, query }` | Pipeline started |
| `query_classified` | `{ type, context }` | Query classification done |
| `claims_identified` | `{ count, claims: [{id, text}] }` | Claims decomposed |
| `evidence_found` | `{ claim_id, claim_text, evidence_for, evidence_against, sources }` | Evidence for one claim (emitted per-claim) |
| `cross_reference` | `{ connections: [{from_id, to_id, type, reason}] }` | Cross-ref with existing KG |
| `verdicts` | `{ verdicts: [{claim_id, text, verdict, confidence, summary}] }` | Final verdicts |
| `research_complete` | `{ research_id, claims, evidence, sources, connections }` | Full structured results |

## Performance Target

- Claim decomposition: < 5 seconds
- Per-claim evidence gathering: 10-30 seconds (parallel)
- Cross-reference + synthesis: < 10 seconds
- Total pipeline: 30 seconds to 3 minutes depending on complexity

## Important Notes

- The research pipeline uses `settings.strong_model` for classification, decomposition, cross-reference, and synthesis steps. It uses `settings.fast_model` for the parallel evidence gathering (speed matters for parallel work).
- The existing `InvestigationRunner` in `engine/src/orchestrator/investigation.py` is NOT modified. Research and Investigation are separate pipelines.
- The research pipeline does ONE gather cycle only -- no re-evaluation loops. This is the key difference from Investigation mode.
- The `existing_claims` parameter allows incremental research: each new query builds on what the workspace already knows.
- Evidence explicitly tracks which claims it supports AND refutes. This is critical for the "contested" verdict.

## Acceptance Criteria

1. `POST /api/v1/research` endpoint exists in Python engine
2. Research pipeline decomposes query into 2-4 checkable claims
3. Evidence is gathered in parallel for each claim (FOR and AGAINST)
4. Cross-reference with existing workspace claims works when `existing_claims` is provided
5. Each claim gets a verdict: confirmed, refuted, contested, unverifiable, or pending
6. Results are structured (claims, evidence, sources, connections) -- not just text
7. SSE events stream progress to the frontend
8. Frontend `ResearchWorkspaceView` renders claims with verdict badges and evidence
9. Workspace knowledge graph is updated with research results
10. Working model updates with confidence, stability, and gaps
11. Build passes, docker-compose services work
12. Total pipeline completes within 3 minutes for typical queries
