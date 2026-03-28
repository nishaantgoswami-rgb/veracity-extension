# models/inquiry.py — LineOfInquiry, InquiryEvaluation

## Bead: Veracity-ala.2

## What to Build

Create `engine/src/models/inquiry.py` with two Pydantic models representing lines of inquiry and their evaluations.

## File: `engine/src/models/inquiry.py`

```python
"""Line of inquiry models for investigation engine v2."""
import uuid
from enum import StrEnum

from pydantic import BaseModel, Field


class InquiryStatus(StrEnum):
    PLANNED = "planned"
    ACTIVE = "active"
    COMPLETE = "complete"
    DEAD_END = "dead_end"
    SPAWNED_CHILDREN = "spawned_children"


class InquiryRecommendation(StrEnum):
    SUFFICIENT = "sufficient"
    INVESTIGATE_FURTHER = "investigate_further"
    NEW_ANGLE = "new_angle"
    DEAD_END = "dead_end"


class InquiryEvaluation(BaseModel):
    """Assistant's evaluation of a junior's findings for one LOI."""
    advanced_understanding: bool = False  # did this LOI advance our understanding?
    key_findings: list[str] = Field(default_factory=list)
    gaps_remaining: list[str] = Field(default_factory=list)
    confidence_delta: float = 0.0  # -1.0 to 1.0
    recommendation: InquiryRecommendation = InquiryRecommendation.SUFFICIENT
    spawn_new_inquiries: list[str] = Field(default_factory=list)  # new questions to ask


class LineOfInquiry(BaseModel):
    """A single line of inquiry — a living part of the investigation."""
    id: str = Field(default_factory=lambda: str(uuid.uuid4()))
    investigation_id: str = ""
    parent_id: str | None = None  # set when spawned from another LOI
    question: str  # the question this LOI investigates
    context: str = ""  # additional context for the junior
    hypothesis: str = ""  # what we expect to find
    source_types_needed: list[str] = Field(default_factory=list)  # news, academic, etc.
    status: InquiryStatus = InquiryStatus.PLANNED
    priority: int = 5  # 1 (highest) to 10 (lowest)
    evidence_ids: list[str] = Field(default_factory=list)
    claim_ids: list[str] = Field(default_factory=list)
    evaluation: InquiryEvaluation | None = None
    max_tool_calls: int = 8
    tool_calls_used: int = 0
```

## Update `engine/src/models/__init__.py`

```python
from .inquiry import InquiryEvaluation, InquiryRecommendation, InquiryStatus, LineOfInquiry
```

## Notes

- `source_types_needed` guides the junior on what kinds of sources to prioritize
- `parent_id` enables tracking inquiry genealogy when the assistant spawns sub-inquiries
- `priority` determines ordering when budget-constrained (lower = higher priority)
- `evaluation` is None until the assistant evaluates the junior's report
