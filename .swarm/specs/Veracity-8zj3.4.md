# 8zj3.4 — Python Pydantic models: Focus, KgNode, KgEdge

## Target File

Create `engine/src/models/focus.py`

## Reference

Read `engine/src/models/results.py` to match the exact style: `StrEnum` for enums, `BaseModel` with `Field(default_factory=...)`, type hints.

## What To Do

### Exact Code to Write

```python
"""Focus and Knowledge Graph models — data layer for Research/Investigation focuses."""
from datetime import datetime
from enum import StrEnum
from typing import Any

from pydantic import BaseModel, Field


class FocusType(StrEnum):
    RESEARCH = "research"
    INVESTIGATION = "investigation"


class FocusStatus(StrEnum):
    ACTIVE = "active"
    PAUSED = "paused"
    COMPLETED = "completed"
    ARCHIVED = "archived"


class ConfidenceLevel(StrEnum):
    LOW = "low"
    MEDIUM = "medium"
    HIGH = "high"
    VERY_HIGH = "very_high"


class NodeType(StrEnum):
    ENTITY = "entity"
    CONCEPT = "concept"
    CLAIM = "claim"
    SOURCE = "source"
    EVENT = "event"


class ProvenanceType(StrEnum):
    INQUIRY = "inquiry"
    ENGINE = "engine"
    USER = "user"


class Focus(BaseModel):
    id: str
    user_id: str
    type: FocusType
    title: str = "Untitled Focus"
    focus_statement: str | None = None
    status: FocusStatus = FocusStatus.ACTIVE
    engine_status: str | None = None
    created_at: datetime | None = None
    updated_at: datetime | None = None


class FocusCreate(BaseModel):
    type: FocusType
    title: str
    focus_statement: str | None = None


class FocusUpdate(BaseModel):
    title: str | None = None
    focus_statement: str | None = None
    status: FocusStatus | None = None
    engine_status: str | None = None


class KgNode(BaseModel):
    id: str
    focus_id: str
    label: str
    node_type: NodeType
    display_name: str | None = None
    confidence_score: float = 0.5
    confidence_level: ConfidenceLevel = ConfidenceLevel.LOW
    provenance_type: ProvenanceType
    provenance_id: str | None = None
    metadata: dict[str, Any] = Field(default_factory=dict)
    created_at: datetime | None = None
    updated_at: datetime | None = None


class KgNodeCreate(BaseModel):
    label: str
    node_type: NodeType
    display_name: str | None = None
    confidence_score: float = 0.5
    confidence_level: ConfidenceLevel = ConfidenceLevel.LOW
    provenance_type: ProvenanceType = ProvenanceType.ENGINE
    provenance_id: str | None = None
    metadata: dict[str, Any] = Field(default_factory=dict)


class KgEdge(BaseModel):
    id: str
    focus_id: str
    from_node_id: str
    to_node_id: str
    relationship_type: str
    label: str | None = None
    confidence_score: float = 0.5
    provenance_type: ProvenanceType
    provenance_id: str | None = None
    created_at: datetime | None = None


class KgEdgeCreate(BaseModel):
    from_node_id: str
    to_node_id: str
    relationship_type: str
    label: str | None = None
    confidence_score: float = 0.5
    provenance_type: ProvenanceType = ProvenanceType.ENGINE
    provenance_id: str | None = None
```

Copy the above Python code **exactly** into `engine/src/models/focus.py`.

## What NOT to Do

- Do NOT put this in `engine/src/models/results.py` — create a NEW file `focus.py`
- Do NOT use `from enum import Enum` — use `from enum import StrEnum` (matches existing pattern in `results.py`)
- Do NOT use `Optional[str]` — use `str | None` (matches modern Python 3.10+ style used in the codebase)
- Do NOT add `model_config` or `Config` class — not needed, plain Pydantic v2
- Do NOT import from other model files — this module is self-contained
- Do NOT add validation logic or custom validators — keep it simple data classes
- Do NOT add `__init__.py` exports yet — that will be handled when repos/APIs import from here

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/engine
python -c "from src.models.focus import Focus, FocusCreate, KgNode, KgNodeCreate, KgEdge, KgEdgeCreate, ConfidenceLevel, NodeType, ProvenanceType, FocusType, FocusStatus, FocusUpdate; print('All imports OK')"
python -c "
from src.models.focus import Focus, FocusType
f = Focus(id='f1', user_id='u1', type=FocusType.RESEARCH, title='Test')
print(f.model_dump())
"
```
