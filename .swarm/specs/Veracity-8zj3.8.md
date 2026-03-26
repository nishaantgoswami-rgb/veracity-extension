# 8zj3.8 — API endpoints: Focus CRUD + inquiry linking

## Target File

Create `engine/src/api/focus.py`

## Reference

Read these files to match exact patterns:
- `engine/src/api/inquiry.py` — endpoint style, Header usage, error handling
- `engine/src/api/__init__.py` — router registration pattern
- `engine/src/main.py` — lifespan repo initialization pattern

## What To Do

### Exact Code to Write for `engine/src/api/focus.py`

```python
"""Focus CRUD API endpoints with inquiry linking."""
import sys
from typing import Any

from fastapi import APIRouter, Header, HTTPException
from pydantic import BaseModel

router = APIRouter()


def _get_focus_repo():
    """Get FocusRepository from api module (set during lifespan init)."""
    api_module = sys.modules.get(__package__) or sys.modules.get("src.api")
    if api_module is None:
        return None
    return getattr(api_module, "focus_repo", None)


class CreateFocusRequest(BaseModel):
    type: str  # "research" or "investigation"
    title: str
    focus_statement: str | None = None


class UpdateFocusRequest(BaseModel):
    title: str | None = None
    focus_statement: str | None = None
    status: str | None = None
    engine_status: str | None = None


@router.post("/focuses")
async def create_focus(
    body: CreateFocusRequest,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Create a new focus (research or investigation)."""
    repo = _get_focus_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    focus = await repo.create_focus(
        user_id=x_user_id,
        type=body.type,
        title=body.title,
        focus_statement=body.focus_statement,
    )
    return focus


@router.get("/focuses")
async def list_focuses(
    x_user_id: str = Header(default="anonymous"),
    type: str | None = None,
    limit: int = 30,
    offset: int = 0,
) -> list[dict[str, Any]]:
    """List focuses for a user, optionally filtered by type."""
    repo = _get_focus_repo()
    if repo is None:
        return []
    return await repo.list_focuses(x_user_id, type=type, limit=limit, offset=offset)


@router.get("/focuses/{focus_id}")
async def get_focus(
    focus_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Get a focus with its linked inquiry IDs."""
    repo = _get_focus_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    focus = await repo.get_focus(focus_id, x_user_id)
    if not focus:
        raise HTTPException(status_code=404, detail="Focus not found")
    # Fetch linked inquiries
    linked = await repo.get_linked_inquiries(focus_id, x_user_id)
    focus["inquiry_ids"] = [inq["id"] for inq in linked]
    return focus


@router.put("/focuses/{focus_id}")
async def update_focus(
    focus_id: str,
    body: UpdateFocusRequest,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Update focus title, focus_statement, status, or engine_status."""
    repo = _get_focus_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    updated = await repo.update_focus(
        id=focus_id,
        user_id=x_user_id,
        title=body.title,
        focus_statement=body.focus_statement,
        status=body.status,
        engine_status=body.engine_status,
    )
    if not updated:
        raise HTTPException(status_code=404, detail="Focus not found")
    return updated


@router.delete("/focuses/{focus_id}")
async def delete_focus(
    focus_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, str]:
    """Delete a focus and cascade delete all linked data."""
    repo = _get_focus_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    deleted = await repo.delete_focus(focus_id, x_user_id)
    if not deleted:
        raise HTTPException(status_code=404, detail="Focus not found")
    return {"status": "deleted"}


@router.post("/focuses/{focus_id}/inquiries/{inquiry_id}")
async def link_inquiry(
    focus_id: str,
    inquiry_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, str]:
    """Link an inquiry to a focus."""
    repo = _get_focus_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    # Verify focus ownership
    focus = await repo.get_focus(focus_id, x_user_id)
    if not focus:
        raise HTTPException(status_code=404, detail="Focus not found")
    await repo.link_inquiry(focus_id, inquiry_id, linked_by="user")
    return {"status": "linked"}


@router.delete("/focuses/{focus_id}/inquiries/{inquiry_id}")
async def unlink_inquiry(
    focus_id: str,
    inquiry_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, str]:
    """Unlink an inquiry from a focus."""
    repo = _get_focus_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    # Verify focus ownership
    focus = await repo.get_focus(focus_id, x_user_id)
    if not focus:
        raise HTTPException(status_code=404, detail="Focus not found")
    await repo.unlink_inquiry(focus_id, inquiry_id)
    return {"status": "unlinked"}
```

## Update `engine/src/api/__init__.py`

Add the focus router import and include it. Find this section:

```python
from .inquiry import router as inquiry_router
from .investigation_engine import router as investigation_engine_router
from .research import router as research_router
```

Add after:

```python
from .focus import router as focus_router
```

Find this section:

```python
# Include researcher engine router
router.include_router(investigation_engine_router)
```

Add after:

```python
# Include focus CRUD router
router.include_router(focus_router)
```

Also add the `focus_repo` module-level variable. Find:

```python
inquiry_repo: "InquiryRepository | None" = None
```

Add after:

```python
focus_repo: "FocusRepository | None" = None
```

And update the TYPE_CHECKING import block. Find:

```python
if TYPE_CHECKING:
    from ..repositories.inquiry_repo import InquiryRepository
```

Replace with:

```python
if TYPE_CHECKING:
    from ..repositories.focus_repo import FocusRepository
    from ..repositories.inquiry_repo import InquiryRepository
```

## Update `engine/src/main.py`

Find this line in the lifespan function:

```python
            api_module.inquiry_repo = InquiryRepository(pool)
```

Add after:

```python
            from .repositories.focus_repo import FocusRepository
            api_module.focus_repo = FocusRepository(pool)
```

Find the two places where `api_module.inquiry_repo = None` is set (in the `except RuntimeError:` block and the `else:` block), and add after each:

```python
            api_module.focus_repo = None
```

## What NOT to Do

- Do NOT modify `engine/src/api/inquiry.py`
- Do NOT add authentication middleware — use `x_user_id` header like existing endpoints
- Do NOT use `Depends()` for repository injection — match the `_get_focus_repo()` function pattern
- Do NOT add request validation beyond Pydantic — the repo layer handles DB constraints
- Do NOT return Pydantic models — return `dict[str, Any]` (matches existing pattern)
- Do NOT add pagination to linked inquiries — the list is small enough to return all

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/engine
python -c "from src.api.focus import router; print('Routes:', [r.path for r in router.routes])"
# Verify __init__.py includes focus_router
grep "focus_router" src/api/__init__.py
# Verify main.py initializes focus_repo
grep "focus_repo" src/main.py
```
