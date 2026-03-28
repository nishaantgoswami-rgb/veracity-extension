# models/investigation.py — InvestigationState, WorkingModel, QueryType

## Bead: Veracity-ala.3

## What to Build

Create `engine/src/models/investigation.py` with investigation state tracking models.

## File: `engine/src/models/investigation.py`

```python
"""Investigation state models for engine v2."""
from enum import StrEnum

from pydantic import BaseModel, Field


class QueryType(StrEnum):
    """Classification of the investigation query."""
    FACTUAL = "factual"
    CURRENT_EVENTS = "current_events"
    CONTESTED = "contested"
    ADVERSARIAL = "adversarial"
    HISTORICAL = "historical"
    COMPARATIVE = "comparative"


class StabilityState(StrEnum):
    SHIFTING = "shifting"
    STABILIZING = "stabilizing"
    STABLE = "stable"


class Contradiction(BaseModel):
    """A detected contradiction between evidence."""
    evidence_id_1: str
    evidence_id_2: str
    description: str


class WorkingModel(BaseModel):
    """The assistant's evolving mental model of the investigation."""
    summary: str = ""  # prose summary of current understanding
    confidence: float = 0.0  # 0.0 to 1.0
    stability: StabilityState = StabilityState.SHIFTING
    key_claims: list[str] = Field(default_factory=list)
    open_questions: list[str] = Field(default_factory=list)
    contradictions: list[Contradiction] = Field(default_factory=list)
    iteration: int = 0  # gather-analyze cycle count


class InvestigationPhase(StrEnum):
    """Current phase of the investigation lifecycle."""
    UNDERSTANDING = "understanding"   # Phase 0
    PLANNING = "planning"             # Phase 1
    GATHERING = "gathering"           # Phase 2
    ANALYSIS = "analysis"             # Phase 3
    SYNTHESIS = "synthesis"           # Phase 4
    CRITIQUE = "critique"             # Phase 5
    COMPLETE = "complete"


class InvestigationState(BaseModel):
    """Full state of an in-progress investigation."""
    id: str
    query: str
    phase: InvestigationPhase = InvestigationPhase.UNDERSTANDING
    query_type: QueryType | None = None
    working_model: WorkingModel = Field(default_factory=WorkingModel)
    line_of_inquiry_ids: list[str] = Field(default_factory=list)
    total_tool_calls: int = 0
    max_tool_calls: int = 30
    gather_analyze_cycles: int = 0
    max_cycles: int = 3
```

## Update `engine/src/models/__init__.py`

```python
from .investigation import (
    Contradiction,
    InvestigationPhase,
    InvestigationState,
    QueryType,
    StabilityState,
    WorkingModel,
)
```

## Notes

- `InvestigationPhase` here is the v2 lifecycle (6 phases). The v1 `InvestigationPhase` in `orchestrator/types.py` (decompose/search/extract/analyze/synthesize/complete) will be kept for backward compat until the integration task (.12) swaps them.
- `WorkingModel` is the assistant's evolving understanding — it grows with each gather-analyze cycle.
- `InvestigationState` tracks the full state machine — the InvestigationRunner reads/writes this.
