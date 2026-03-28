# models/results.py + request.py — Migrate types from orchestrator/types.py

## Bead: Veracity-ala.5

## What to Build

Move the Pydantic models from `engine/src/orchestrator/types.py` into proper model files under `engine/src/models/`, then add re-exports so existing imports don't break.

## File: `engine/src/models/request.py`

```python
"""Investigation request models."""
from enum import StrEnum

from pydantic import BaseModel


class InvestigationDepth(StrEnum):
    QUICK_CHECK = "quick_check"
    INVESTIGATION = "investigation"
    DEEP = "deep"


class InvestigationRequest(BaseModel):
    query: str
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION
    user_id: str = ""
    investigation_id: str = ""  # assigned by the API layer
    timezone: str = ""  # e.g. "Asia/Kolkata"
    language: str = ""  # e.g. "en-US"
```

## File: `engine/src/models/results.py`

```python
"""Investigation result models — output contract."""
from enum import StrEnum

from pydantic import BaseModel, Field

from .request import InvestigationDepth


class InvestigationPhase(StrEnum):
    """Legacy v1 phases — kept for output compat."""
    DECOMPOSE = "decompose"
    SEARCH = "search"
    EXTRACT = "extract"
    ANALYZE = "analyze"
    SYNTHESIZE = "synthesize"
    COMPLETE = "complete"


class ClaimResult(BaseModel):
    text: str
    status: str  # verified, disputed, unverified, opinion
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

## Modify: `engine/src/orchestrator/types.py` (backward compat re-exports)

Replace entire contents with:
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

## Update: `engine/src/models/__init__.py`

Add:
```python
from .request import InvestigationDepth, InvestigationRequest
from .results import ClaimResult, InvestigationPhase, InvestigationResult, SourceResult
```

## Verification

After this change, the following imports must still work (existing code uses them):
- `from .orchestrator.types import InvestigationResult` (in investigation_store.py)
- `from .orchestrator import InvestigationOrchestrator, InvestigationRequest` (in api.py)
- `from .types import ClaimResult, InvestigationResult, SourceResult` (in agent.py)

Do NOT modify agent.py, api.py, or investigation_store.py — they should work via re-exports.
