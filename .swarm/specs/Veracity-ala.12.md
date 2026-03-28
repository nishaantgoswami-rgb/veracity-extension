# events.py + config.py + api.py + main.py — Integration

## Bead: Veracity-ala.12

## What to Build

Wire the v2 architecture into the existing application. Four files to modify.

## 1. `engine/src/events.py` — Add new SSE event types

Add these new values to `SSEEventType`:
```python
    # v2 events
    QUERY_CLASSIFIED = "query_classified"
    INQUIRY_PLANNED = "inquiry_planned"
    INQUIRY_STARTED = "inquiry_started"
    EVIDENCE_FOUND = "evidence_found"
    INQUIRY_COMPLETE = "inquiry_complete"
    INQUIRY_KILLED = "inquiry_killed"
    EVALUATION_COMPLETE = "evaluation_complete"
    CONTRADICTION_DETECTED = "contradiction_detected"
    WORKING_MODEL_UPDATED = "working_model_updated"
    SYNTHESIS_STARTED = "synthesis_started"
    CRITIQUE_RESULT = "critique_result"
```

Extend `orchestrator_event_to_sse()` to handle new event types. Each new event maps directly — the event dict from the EventBus already has the right shape:

```python
    elif event_type == "query_classified":
        return SSEEvent(event=SSEEventType.QUERY_CLASSIFIED, data={
            "type": event.get("type", ""),
            "strategy": event.get("strategy", {}),
        })
    elif event_type == "inquiry_planned":
        return SSEEvent(event=SSEEventType.INQUIRY_PLANNED, data={
            "id": event.get("id", ""),
            "question": event.get("question", ""),
            "priority": event.get("priority", 5),
            "hypothesis": event.get("hypothesis", ""),
        })
    # ... etc for all new types
```

Keep ALL existing event handling — v1 events still work.

## 2. `engine/src/config.py` — Multi-model config

Current `config.py`:
```python
class Settings(BaseSettings):
    host: str = "0.0.0.0"
    port: int = 8000
    postgres_url: str = ""
    falkordb_host: str = "localhost"
    falkordb_port: int = 6379
    lancedb_path: str = "/app/data/lancedb"
    llm_model: str = "minimax/MiniMax-M2.5-highspeed"
    model_config = {"env_prefix": "VERACITY_"}
```

Change to:
```python
class Settings(BaseSettings):
    host: str = "0.0.0.0"
    port: int = 8000
    postgres_url: str = ""
    falkordb_host: str = "localhost"
    falkordb_port: int = 6379
    lancedb_path: str = "/app/data/lancedb"

    # Two-tier model config
    fast_model: str = "minimax/MiniMax-M2.5-highspeed"    # juniors
    strong_model: str = "anthropic/claude-sonnet-4-20250514"  # assistant, synthesizer, critic

    # Keep llm_model as alias for backward compat
    llm_model: str = "minimax/MiniMax-M2.5-highspeed"

    # Investigation limits
    max_gather_cycles: int = 3
    max_parallel_juniors: int = 4
    junior_tool_budget: int = 8

    model_config = {"env_prefix": "VERACITY_"}
```

## 3. `engine/src/api.py` — Swap orchestrator reference

In `api.py`, change the import and usage:

```python
# Old:
from .orchestrator import InvestigationOrchestrator
# New:
from .orchestrator.investigation import InvestigationRunner
```

Change the global variable:
```python
# Old:
orchestrator: InvestigationOrchestrator | None = None
# New:
runner: InvestigationRunner | None = None
```

In `run_investigation()`, change:
```python
# Old:
async for event in orchestrator.investigate(inv_request):
# New:
async for event in runner.run(inv_request):
```

## 4. `engine/src/main.py` — Swap initialization

In the lifespan function:
```python
# Old:
api_module.orchestrator = InvestigationOrchestrator()
# New:
from .orchestrator.investigation import InvestigationRunner
api_module.runner = InvestigationRunner()
```

## Reference: Current api.py structure

The current api.py has these key parts:
- `orchestrator` and `store` globals set by main.py lifespan
- `POST /investigate` — creates queue, spawns background task
- `GET /investigate/{id}/stream` — reads from queue, yields SSE
- `GET /investigate/{id}` — returns completed result
- `run_investigation()` — background task that calls orchestrator.investigate()

The stream endpoint reads from the same asyncio.Queue pattern — this doesn't change. The InvestigationRunner.run() yields the same event dict format.

## Verification

After integration:
1. `POST /investigate` should start a v2 investigation
2. `GET /investigate/{id}/stream` should emit v2 events (query_classified, inquiry_planned, etc.)
3. `GET /investigate/{id}` should return the same InvestigationResult JSON shape
4. No changes to the Rust API proxy needed — it passes SSE through transparently
