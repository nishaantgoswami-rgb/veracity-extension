# api.py + main.py — Swap to InvestigationRunner

## Bead: Veracity-mol-lhmf

## What to Build

Two small changes: swap InvestigationOrchestrator → InvestigationRunner in api.py and main.py.

## Changes to `engine/src/api.py`

### 1. Change import

```python
# Old:
from .orchestrator import InvestigationOrchestrator
# New:
from .orchestrator.investigation import InvestigationRunner
```

Keep the other imports unchanged.

### 2. Change global variable

```python
# Old:
orchestrator: InvestigationOrchestrator | None = None
# New:
runner: InvestigationRunner | None = None
```

### 3. Change usage in run_investigation()

Find where `orchestrator.investigate(inv_request)` is called and change to:
```python
runner.run(inv_request)
```

Also update any reference to the `orchestrator` global to `runner`.

## Changes to `engine/src/main.py`

### In the lifespan function

```python
# Old:
from .orchestrator import InvestigationOrchestrator
api_module.orchestrator = InvestigationOrchestrator()

# New:
from .orchestrator.investigation import InvestigationRunner
api_module.runner = InvestigationRunner()
```

## Notes

- The InvestigationRunner.run() yields the same event dict format as InvestigationOrchestrator.investigate()
- The SSE stream endpoint reads from asyncio.Queue — no changes needed there
- No changes to the Rust API proxy needed
- Keep InvestigationRequest import from .orchestrator (re-exports still work)
