# 8zj3.5 — Python Pydantic models: Hypothesis, EngineActivity

## Target File

Create `engine/src/models/investigation.py`

## Reference

Read `engine/src/models/results.py` and `engine/src/models/focus.py` (created in 8zj3.4) for style. Use `StrEnum`, `BaseModel`, `Field(default_factory=...)`.

## What To Do

### Exact Code to Write

```python
"""Investigation-specific models — hypotheses and engine activity log."""
from datetime import datetime
from enum import StrEnum
from typing import Any

from pydantic import BaseModel, Field


class HypothesisStatus(StrEnum):
    ACTIVE = "active"
    CONFIRMED = "confirmed"
    REFUTED = "refuted"
    ABANDONED = "abandoned"


class Hypothesis(BaseModel):
    id: str
    focus_id: str
    statement: str
    status: HypothesisStatus = HypothesisStatus.ACTIVE
    confidence_score: float = 0.5
    reasoning: str | None = None
    supporting_node_ids: list[str] = Field(default_factory=list)
    contradicting_node_ids: list[str] = Field(default_factory=list)
    created_at: datetime | None = None
    updated_at: datetime | None = None


class HypothesisCreate(BaseModel):
    statement: str
    status: HypothesisStatus = HypothesisStatus.ACTIVE
    confidence_score: float = 0.5
    reasoning: str | None = None
    supporting_node_ids: list[str] = Field(default_factory=list)
    contradicting_node_ids: list[str] = Field(default_factory=list)


class HypothesisUpdate(BaseModel):
    statement: str | None = None
    status: HypothesisStatus | None = None
    confidence_score: float | None = None
    reasoning: str | None = None
    supporting_node_ids: list[str] | None = None
    contradicting_node_ids: list[str] | None = None


class EngineActivity(BaseModel):
    id: str
    focus_id: str
    activity_kind: str
    message: str | None = None
    detail: dict[str, Any] | None = None
    node_ids: list[str] = Field(default_factory=list)
    created_at: datetime | None = None


class EngineActivityCreate(BaseModel):
    activity_kind: str
    message: str | None = None
    detail: dict[str, Any] | None = None
    node_ids: list[str] = Field(default_factory=list)
```

Copy the above Python code **exactly** into `engine/src/models/investigation.py`.

## Important: Existing File Check

There is already a file at `engine/src/models/results.py` that defines `InvestigationResult`, `InvestigationPhase`, etc. Do NOT modify that file. The new `investigation.py` is for the **Focus-scoped** investigation models (hypotheses, activity log), not the one-shot investigation results.

## What NOT to Do

- Do NOT modify `engine/src/models/results.py` — leave it as-is
- Do NOT import from `results.py` — these models are independent
- Do NOT reuse the `InvestigationPhase` enum from `results.py` — `activity_kind` is a free-form TEXT, not an enum
- Do NOT add `FocusType` or `NodeType` here — those are in `focus.py`
- Do NOT use `Optional[str]` — use `str | None`
- Do NOT add validation logic beyond what Pydantic provides by default

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/engine
python -c "from src.models.investigation import Hypothesis, HypothesisCreate, HypothesisUpdate, HypothesisStatus, EngineActivity, EngineActivityCreate; print('All imports OK')"
python -c "
from src.models.investigation import Hypothesis, HypothesisStatus
h = Hypothesis(id='h1', focus_id='f1', statement='Test hypothesis')
print(h.model_dump())
print('status:', h.status)  # Should print 'active'
"
```
