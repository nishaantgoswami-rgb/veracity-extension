# models/results.py — InvestigationResult + re-export from types.py

## Bead: Veracity-mol-ziig

## What to Build

Create `engine/src/models/results.py` with result models moved from `engine/src/orchestrator/types.py`. Then update types.py to re-export so existing imports keep working.

## File: `engine/src/models/results.py`

```python
"""Investigation result models — output contract."""
from enum import StrEnum

from pydantic import BaseModel, Field

from .request import InvestigationDepth


class InvestigationPhase(StrEnum):
    DECOMPOSE = "decompose"
    SEARCH = "search"
    EXTRACT = "extract"
    ANALYZE = "analyze"
    SYNTHESIZE = "synthesize"
    COMPLETE = "complete"


class ClaimResult(BaseModel):
    text: str
    status: str
    confidence: float = 0.5
    evidence: list[dict] = Field(default_factory=list)


class SourceResult(BaseModel):
    url: str
    title: str
    source_type: str
    credibility_indicators: dict = Field(default_factory=dict)


class InvestigationResult(BaseModel):
    investigation_id: str
    query: str
    summary: str = ""
    claims: list[ClaimResult] = Field(default_factory=list)
    sources: list[SourceResult] = Field(default_factory=list)
    narratives: list[dict] = Field(default_factory=list)
    timeline: list[dict] = Field(default_factory=list)
    gaps: list[str] = Field(default_factory=list)
    follow_up_questions: list[str] = Field(default_factory=list)
    phase: InvestigationPhase = InvestigationPhase.COMPLETE
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION
```

## Modify: `engine/src/orchestrator/types.py`

Replace ENTIRE contents with re-exports:
```python
"""Types for investigation — re-exported from models/ for backward compat."""
from ..models.request import InvestigationDepth, InvestigationRequest
from ..models.results import ClaimResult, InvestigationPhase, InvestigationResult, SourceResult

__all__ = [
    "ClaimResult",
    "InvestigationDepth",
    "InvestigationPhase",
    "InvestigationRequest",
    "InvestigationResult",
    "SourceResult",
]
```

## Update `engine/src/models/__init__.py`

Add:
```python
from .results import ClaimResult, InvestigationPhase, InvestigationResult, SourceResult
```

## Verification

These imports MUST still work after the change:
- `from ..orchestrator.types import InvestigationResult` (used in investigation_store.py)
- `from .types import ClaimResult, SourceResult` (used in agent.py)
