# Task 6: Investigation Mode -- Researcher Engine Autonomous Loop

## Overview

The Researcher Engine is what makes Investigation mode fundamentally different from Research mode. While Research runs a single pipeline per user query, the Researcher Engine **autonomously and continuously** enriches the knowledge graph. It identifies gaps in what is known, searches for new evidence, evaluates findings, and updates the working model -- all without user interaction.

Think of it as a tireless research assistant that keeps digging while you sleep.

## Dependencies

- Task 4 (workspace data model -- KG types and store)
- Task 5 (research pipeline -- reuses evidence gathering and cross-reference logic)

## Architecture

```
Researcher Engine (per Investigation workspace)
    |
    v
[Identify Gaps] -- What don't we know yet?
    |               - Claims with low confidence
    |               - Claims with no counter-evidence
    |               - Sources that need verification
    |               - Connections that need exploration
    |
    v
[Plan Searches] -- What should we look for?
    |
    v
[Gather Evidence] -- Search the web autonomously
    |
    v
[Evaluate] -- How does new evidence change things?
    |
    v
[Update Graph] -- Update KG + working model
    |
    v
[Wait] -- Configurable interval (default: 5 min)
    |
    v
[Loop back to Identify Gaps]
```

## Backend Changes (Python Engine)

### Researcher Engine class

**File to create:** `engine/src/orchestrator/researcher_engine.py`

```python
"""ResearcherEngine -- autonomous background loop for Investigation workspaces."""
import asyncio
import json
import logging
import time
import uuid
from enum import Enum
from collections.abc import AsyncGenerator
from litellm import acompletion
from ..config import settings

logger = logging.getLogger(__name__)

class EngineState(str, Enum):
    ACTIVE = "active"
    PAUSED = "paused"
    COMPLETE = "complete"

class ResearcherEngine:
    """Autonomous research loop for a single Investigation workspace.

    NOT an LLM agent -- a state machine that orchestrates LLM calls and
    search tools in a continuous gap-filling loop.
    """

    def __init__(self, workspace_id: str, poll_interval: int = 300):
        self.workspace_id = workspace_id
        self.poll_interval = poll_interval  # seconds between cycles
        self.state = EngineState.ACTIVE
        self._task: asyncio.Task | None = None
        self._event_queue: asyncio.Queue[dict] = asyncio.Queue()
        self._knowledge_graph: dict = {
            "claims": [], "evidence": [], "sources": [], "connections": []
        }
        self._working_model: dict = {
            "summary": "", "confidence": 0, "stability": "shifting", "gaps": []
        }
        self._cycle_count = 0

    # ── Lifecycle ──

    def start(self, initial_kg: dict | None = None, initial_model: dict | None = None):
        """Start the autonomous loop as a background task."""
        if initial_kg:
            self._knowledge_graph = initial_kg
        if initial_model:
            self._working_model = initial_model
        self.state = EngineState.ACTIVE
        self._task = asyncio.create_task(self._run_loop())
        logger.info("ResearcherEngine started for workspace %s", self.workspace_id)

    def pause(self):
        """Pause the loop (completes current cycle, then stops)."""
        self.state = EngineState.PAUSED
        self._emit("engine_paused", {"workspace_id": self.workspace_id})
        logger.info("ResearcherEngine paused for workspace %s", self.workspace_id)

    def resume(self):
        """Resume a paused engine."""
        if self.state == EngineState.PAUSED:
            self.state = EngineState.ACTIVE
            self._task = asyncio.create_task(self._run_loop())
            self._emit("engine_resumed", {"workspace_id": self.workspace_id})
            logger.info("ResearcherEngine resumed for workspace %s", self.workspace_id)

    def stop(self):
        """Stop and mark complete."""
        self.state = EngineState.COMPLETE
        if self._task and not self._task.done():
            self._task.cancel()
        self._emit("engine_complete", {"workspace_id": self.workspace_id})

    def update_kg(self, kg: dict):
        """Update the engine's copy of the knowledge graph (called when user adds research)."""
        self._knowledge_graph = kg

    # ── SSE stream ──

    async def stream_events(self) -> AsyncGenerator[str, None]:
        """Yield SSE events as they happen."""
        while self.state != EngineState.COMPLETE:
            try:
                event = await asyncio.wait_for(self._event_queue.get(), timeout=30)
                yield f"event: {event['event']}\ndata: {json.dumps(event['data'])}\n\n"
            except asyncio.TimeoutError:
                # Send heartbeat to keep connection alive
                yield f"event: heartbeat\ndata: {json.dumps({'ts': time.time()})}\n\n"

    def _emit(self, event: str, data: dict):
        """Emit an event to the SSE stream."""
        try:
            self._event_queue.put_nowait({"event": event, "data": data})
        except asyncio.QueueFull:
            logger.warning("Event queue full, dropping event: %s", event)

    # ── Main loop ──

    async def _run_loop(self):
        """The autonomous research loop."""
        while self.state == EngineState.ACTIVE:
            self._cycle_count += 1
            cycle_id = f"cycle_{self._cycle_count}"

            try:
                self._emit("cycle_start", {
                    "cycle": self._cycle_count,
                    "workspace_id": self.workspace_id,
                })

                # Step 1: Identify gaps
                gaps = await self._identify_gaps()
                if not gaps:
                    self._emit("no_gaps_found", {
                        "message": "Knowledge graph appears comprehensive. Waiting for changes.",
                    })
                    # If no gaps found, increase wait time
                    await asyncio.sleep(self.poll_interval * 2)
                    continue

                self._emit("gaps_identified", {
                    "count": len(gaps),
                    "gaps": gaps[:5],  # top 5 for SSE (don't flood)
                })

                # Step 2: Plan searches for top gaps
                search_plans = await self._plan_searches(gaps[:3])  # focus on top 3 gaps
                self._emit("searches_planned", {"count": len(search_plans)})

                # Step 3: Gather evidence
                new_evidence, new_sources = await self._gather_evidence(search_plans)
                self._emit("evidence_gathered", {
                    "evidence_count": len(new_evidence),
                    "source_count": len(new_sources),
                })

                # Step 4: Evaluate impact on existing claims
                updates = await self._evaluate_evidence(new_evidence, new_sources)
                self._emit("evaluation_complete", {
                    "claims_updated": len(updates.get("claim_updates", [])),
                    "new_connections": len(updates.get("new_connections", [])),
                })

                # Step 5: Update knowledge graph
                self._apply_updates(new_evidence, new_sources, updates)
                self._emit("graph_updated", {
                    "total_claims": len(self._knowledge_graph["claims"]),
                    "total_evidence": len(self._knowledge_graph["evidence"]),
                    "total_sources": len(self._knowledge_graph["sources"]),
                    "working_model": self._working_model,
                })

                self._emit("cycle_complete", {
                    "cycle": self._cycle_count,
                    "next_cycle_in": self.poll_interval,
                })

            except Exception as e:
                logger.error("Researcher engine cycle %d failed: %s", self._cycle_count, e)
                self._emit("cycle_error", {
                    "cycle": self._cycle_count,
                    "error": str(e),
                })

            # Wait before next cycle
            if self.state == EngineState.ACTIVE:
                await asyncio.sleep(self.poll_interval)

    # ── Pipeline steps ──

    async def _identify_gaps(self) -> list[dict]:
        """Use LLM to identify gaps in the knowledge graph."""
        # ... (see detailed implementation below)

    async def _plan_searches(self, gaps: list[dict]) -> list[dict]:
        """Plan search queries to fill identified gaps."""
        # ... (see detailed implementation below)

    async def _gather_evidence(self, search_plans: list[dict]) -> tuple[list, list]:
        """Execute searches and extract evidence."""
        # ... reuse search tools from engine/src/orchestrator/tools/

    async def _evaluate_evidence(self, evidence: list, sources: list) -> dict:
        """Evaluate how new evidence affects existing claims."""
        # ... (see detailed implementation below)

    async def _apply_updates(self, evidence: list, sources: list, updates: dict):
        """Apply updates to the internal knowledge graph and working model."""
        # ... mutate self._knowledge_graph and self._working_model
```

### Pipeline step details

#### `_identify_gaps()`

Uses STRONG_MODEL to analyze the current knowledge graph and identify:

1. **Low-confidence claims**: Claims with confidence < 0.5 that need more evidence
2. **Uncontested claims**: Claims with evidence only on one side (no counter-evidence searched)
3. **Stale sources**: Sources older than a configurable threshold that might have updates
4. **Missing connections**: Claims that seem related but have no explicit connection
5. **Verification needs**: Claims based on a single source

Returns a prioritized list of gaps:
```python
[
    {"type": "low_confidence", "claim_id": "...", "claim_text": "...", "confidence": 0.3, "priority": 9},
    {"type": "uncontested", "claim_id": "...", "claim_text": "...", "side": "supports_only", "priority": 7},
    {"type": "single_source", "claim_id": "...", "source_id": "...", "priority": 6},
]
```

#### `_plan_searches(gaps)`

Uses FAST_MODEL to generate search queries for each gap:
```python
[
    {"gap": gap_dict, "queries": ["search query 1", "search query 2", "search query 3"]},
]
```

For `low_confidence` gaps, search for confirming AND disconfirming evidence.
For `uncontested` gaps, search for the opposite side's evidence.
For `single_source` gaps, search for corroboration from other sources.

#### `_gather_evidence(search_plans)`

Reuses the same SearXNG search tools from `engine/src/orchestrator/tools/`. Runs searches in parallel via `asyncio.gather`. For each search result, uses FAST_MODEL to extract relevant evidence.

#### `_evaluate_evidence(evidence, sources)`

Uses STRONG_MODEL to:
1. Match new evidence to existing claims
2. Determine if evidence supports or refutes each claim
3. Re-evaluate claim confidence
4. Identify new connections
5. Update working model confidence and stability

Returns:
```python
{
    "claim_updates": [{"claim_id": "...", "new_confidence": 0.7, "new_verdict": "confirmed"}],
    "new_connections": [{"from": "...", "to": "...", "type": "supports"}],
    "model_update": {"confidence": 0.65, "stability": "stabilizing", "gaps": ["..."]}
}
```

### Engine registry (managing multiple engines)

**File to create:** `engine/src/orchestrator/engine_registry.py`

```python
"""Registry for active ResearcherEngine instances."""
from typing import Dict
from .researcher_engine import ResearcherEngine, EngineState

class EngineRegistry:
    """Singleton registry tracking all active researcher engines."""

    _engines: Dict[str, ResearcherEngine] = {}

    @classmethod
    def start(cls, workspace_id: str, initial_kg: dict | None = None,
              initial_model: dict | None = None, poll_interval: int = 300) -> ResearcherEngine:
        """Start a new engine for a workspace."""
        if workspace_id in cls._engines:
            existing = cls._engines[workspace_id]
            if existing.state == EngineState.ACTIVE:
                return existing  # Already running
            # Stopped/paused -- create new
        engine = ResearcherEngine(workspace_id, poll_interval)
        engine.start(initial_kg, initial_model)
        cls._engines[workspace_id] = engine
        return engine

    @classmethod
    def get(cls, workspace_id: str) -> ResearcherEngine | None:
        return cls._engines.get(workspace_id)

    @classmethod
    def pause(cls, workspace_id: str) -> bool:
        engine = cls._engines.get(workspace_id)
        if engine:
            engine.pause()
            return True
        return False

    @classmethod
    def resume(cls, workspace_id: str) -> bool:
        engine = cls._engines.get(workspace_id)
        if engine:
            engine.resume()
            return True
        return False

    @classmethod
    def stop(cls, workspace_id: str) -> bool:
        engine = cls._engines.get(workspace_id)
        if engine:
            engine.stop()
            del cls._engines[workspace_id]
            return True
        return False
```

### API endpoints for engine control

**File to create:** `engine/src/api/investigation_engine.py`

```python
from fastapi import APIRouter, HTTPException
from fastapi.responses import StreamingResponse
from pydantic import BaseModel
from ..orchestrator.engine_registry import EngineRegistry

router = APIRouter(prefix="/investigation")

class StartEngineRequest(BaseModel):
    workspace_id: str
    initial_kg: dict | None = None
    initial_model: dict | None = None
    poll_interval: int = 300

@router.post("/{workspace_id}/start")
async def start_engine(workspace_id: str, request: StartEngineRequest):
    engine = EngineRegistry.start(
        workspace_id,
        initial_kg=request.initial_kg,
        initial_model=request.initial_model,
        poll_interval=request.poll_interval,
    )
    return {"status": "started", "workspace_id": workspace_id}

@router.post("/{workspace_id}/pause")
async def pause_engine(workspace_id: str):
    if not EngineRegistry.pause(workspace_id):
        raise HTTPException(404, "No engine running for this workspace")
    return {"status": "paused", "workspace_id": workspace_id}

@router.post("/{workspace_id}/resume")
async def resume_engine(workspace_id: str):
    if not EngineRegistry.resume(workspace_id):
        raise HTTPException(404, "No engine found for this workspace")
    return {"status": "resumed", "workspace_id": workspace_id}

@router.post("/{workspace_id}/stop")
async def stop_engine(workspace_id: str):
    if not EngineRegistry.stop(workspace_id):
        raise HTTPException(404, "No engine found for this workspace")
    return {"status": "stopped", "workspace_id": workspace_id}

@router.get("/{workspace_id}/stream")
async def stream_engine(workspace_id: str):
    engine = EngineRegistry.get(workspace_id)
    if not engine:
        raise HTTPException(404, "No engine running for this workspace")
    return StreamingResponse(
        engine.stream_events(),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )

@router.get("/{workspace_id}/status")
async def engine_status(workspace_id: str):
    engine = EngineRegistry.get(workspace_id)
    if not engine:
        return {"status": "not_running", "workspace_id": workspace_id}
    return {
        "status": engine.state.value,
        "workspace_id": workspace_id,
        "cycle_count": engine._cycle_count,
    }
```

### Register routers

**File to modify:** `engine/src/api/__init__.py`

```python
from .investigation_engine import router as investigation_engine_router
router.include_router(investigation_engine_router)
```

## Rust API Changes

Proxy all `/api/investigation/*` endpoints to the engine. Follow the same pattern as investigate and inquiry proxies.

New routes to proxy:
- `POST /api/investigation/{workspace_id}/start`
- `POST /api/investigation/{workspace_id}/pause`
- `POST /api/investigation/{workspace_id}/resume`
- `POST /api/investigation/{workspace_id}/stop`
- `GET /api/investigation/{workspace_id}/stream` (SSE)
- `GET /api/investigation/{workspace_id}/status`

## Frontend Changes

### New API functions

**File to create:** `crates/desktop/ui/src/lib/api/researcher-engine.ts`

```typescript
import { getAccessToken } from '../stores/auth';

const API_BASE = '/api';

export async function startEngine(workspaceId: string, initialKg?: object, initialModel?: object): Promise<void> {
  const token = getAccessToken();
  await fetch(`${API_BASE}/investigation/${workspaceId}/start`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: JSON.stringify({ workspace_id: workspaceId, initial_kg: initialKg, initial_model: initialModel }),
  });
}

export async function pauseEngine(workspaceId: string): Promise<void> { /* ... */ }
export async function resumeEngine(workspaceId: string): Promise<void> { /* ... */ }
export async function stopEngine(workspaceId: string): Promise<void> { /* ... */ }

export interface EngineStreamCallbacks {
  onCycleStart?: (cycle: number) => void;
  onGapsIdentified?: (gaps: Array<{ type: string; claim_text: string; priority: number }>) => void;
  onEvidenceGathered?: (data: { evidence_count: number; source_count: number }) => void;
  onGraphUpdated?: (data: { total_claims: number; total_evidence: number; working_model: object }) => void;
  onCycleComplete?: (data: { cycle: number; next_cycle_in: number }) => void;
  onEnginePaused?: () => void;
  onEngineResumed?: () => void;
  onEngineComplete?: () => void;
  onError?: (message: string) => void;
}

export function streamEngine(workspaceId: string, callbacks: EngineStreamCallbacks): { abort: () => void; done: Promise<void> } {
  // Same SSE pattern as investigation.ts and inquiry.ts
  // GET /api/investigation/{workspaceId}/stream
  // Parse SSE events and dispatch to callbacks
  // ...
}
```

### Investigation workspace view component

**File to create:** `crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte`

This extends the Research workspace view with:

1. **Engine status indicator**: Active (green pulsing dot), Paused (yellow), Complete (gray checkmark)
2. **Pause/Resume controls**: Button to pause/resume the engine
3. **Activity feed**: Shows autonomous actions as they happen
4. **Organism visualization**: Existing `InvestigationOrganism` component (already in codebase) renders the evolving knowledge graph
5. **Cycle counter**: "Cycle 3 -- Next update in 4:32"

Layout:
```
+-----------------------------------------------+
| Investigation: [Title]      [Engine: Active]   |
|                             [Pause] [Stop]     |
+-----------------------------------------------+
| Working Model                                  |
| Confidence: 0.65  Stability: stabilizing       |
+-----------------------------------------------+
| [Organism / KG Visualization]                  |
|                                                |
+-----------------------------------------------+
| Activity Feed                                  |
| 14:32 -- Found new evidence from reuters.com   |
| 14:30 -- Searching for counter-evidence on...  |
| 14:28 -- Gap identified: Claim 3 has no...     |
+-----------------------------------------------+
| Claims (expanded view like Research)           |
+-----------------------------------------------+
| [Ask a question...]                            |
+-----------------------------------------------+
```

### Activity feed component

**File to create:** `crates/desktop/ui/src/lib/components/workspace/ActivityFeed.svelte`

```svelte
<script lang="ts">
  interface ActivityItem {
    ts: number;
    event: string;
    message: string;
    detail?: string;
  }

  let { activities }: { activities: ActivityItem[] } = $props();

  function formatTime(ts: number): string {
    return new Date(ts * 1000).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }
</script>

<div class="activity-feed">
  <h3 class="feed-title">Activity</h3>
  <div class="feed-list">
    {#each activities.slice().reverse() as activity}
      <div class="feed-item">
        <span class="feed-time">{formatTime(activity.ts)}</span>
        <span class="feed-message">{activity.message}</span>
      </div>
    {/each}
    {#if activities.length === 0}
      <p class="feed-empty">Engine is starting up...</p>
    {/if}
  </div>
</div>
```

### Update sidebar integration

When task 3's sidebar is clicked on an investigation workspace, render `InvestigationWorkspaceView` in the main area.

### Update workspace store on engine events

The engine stream callbacks should update the workspace store:

```typescript
// When graph_updated event arrives
callbacks.onGraphUpdated = (data) => {
  workspaceStore.updateKnowledgeGraph(workspaceId, data.knowledge_graph);
  workspaceStore.updateWorkingModel(workspaceId, data.working_model);
};

// When engine pauses/completes
callbacks.onEnginePaused = () => {
  workspaceStore.setEngineStatus(workspaceId, 'paused');
};
```

## SSE Event Schema

| Event | Data | Description |
|---|---|---|
| `cycle_start` | `{ cycle, workspace_id }` | New research cycle beginning |
| `gaps_identified` | `{ count, gaps: [{type, claim_text, priority}] }` | Gaps found in KG |
| `no_gaps_found` | `{ message }` | KG appears comprehensive |
| `searches_planned` | `{ count }` | Search queries planned |
| `evidence_gathered` | `{ evidence_count, source_count }` | New evidence found |
| `evaluation_complete` | `{ claims_updated, new_connections }` | Evidence evaluated |
| `graph_updated` | `{ total_claims, total_evidence, total_sources, working_model }` | KG updated |
| `cycle_complete` | `{ cycle, next_cycle_in }` | Cycle done |
| `cycle_error` | `{ cycle, error }` | Cycle failed |
| `engine_paused` | `{ workspace_id }` | Engine paused |
| `engine_resumed` | `{ workspace_id }` | Engine resumed |
| `engine_complete` | `{ workspace_id }` | Engine stopped |
| `heartbeat` | `{ ts }` | Keep-alive signal |

## Configuration

Add to `engine/src/config.py`:

```python
# Researcher Engine
researcher_poll_interval: int = 300     # seconds between cycles (5 min)
researcher_max_cycles: int = 100        # stop after N cycles
researcher_max_gaps_per_cycle: int = 3  # max gaps to research per cycle
```

Environment overrides: `VERACITY_RESEARCHER_POLL_INTERVAL`, etc.

## Important Notes

- The ResearcherEngine is an in-memory Python object. If the engine process restarts, all running engines are lost. This is acceptable for now -- the workspace KG is persisted on the frontend, and the engine can be restarted.
- The `EngineRegistry` is a simple class-level dict. Not suitable for multi-worker deployment. This is fine for the single-worker docker-compose setup.
- The engine should NOT run LLM calls during pause -- it should complete the current step and stop.
- The `poll_interval` default of 5 minutes prevents excessive API/LLM costs while keeping the investigation reasonably fresh.
- Reuse as much code as possible from task 5's research pipeline for the evidence gathering and evaluation steps.

## Acceptance Criteria

1. `ResearcherEngine` class starts, pauses, resumes, and stops correctly
2. Engine runs autonomously in background, identifying gaps and searching for evidence
3. Gap identification uses LLM to analyze the knowledge graph
4. Evidence gathering reuses existing SearXNG search tools
5. New evidence updates claim confidence and verdicts
6. Working model evolves with each cycle (confidence, stability, gaps)
7. SSE events stream engine activity to the frontend
8. Pause/resume controls work from the frontend
9. Activity feed shows autonomous actions in real-time
10. Engine status indicator in sidebar reflects current state
11. `EngineRegistry` manages multiple concurrent engines (one per workspace)
12. Configuration is environment-overridable
13. Build passes, docker-compose services work
