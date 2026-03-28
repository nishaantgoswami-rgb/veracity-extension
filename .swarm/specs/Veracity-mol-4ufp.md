# models/request.py — InvestigationRequest + InvestigationDepth

## Bead: Veracity-mol-4ufp

## What to Build

Create `engine/src/models/request.py`. Move these two models from `engine/src/orchestrator/types.py` — identical code, just new file.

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
    investigation_id: str = ""
    timezone: str = ""
    language: str = ""
```

## Update `engine/src/models/__init__.py`

Add:
```python
from .request import InvestigationDepth, InvestigationRequest
```

## Do NOT modify `engine/src/orchestrator/types.py` yet — that's a separate bead.
