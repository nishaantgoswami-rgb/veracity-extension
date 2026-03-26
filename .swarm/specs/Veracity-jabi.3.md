# jabi.3 — API endpoint: engine activity + review queue

## Summary

Add REST endpoints for the engine activity log and review queue. These are consumed by the ActivityFeed component (jabi.2) and the InvestigationFocusView (jabi.6).

## Target Files

- Create `engine/src/api/activity.py`
- Modify `engine/src/api/main.py` (or wherever routers are registered) to include the new router

## Reference

- Read `engine/src/api/investigation_engine.py` for router patterns (APIRouter, prefix, HTTPException)
- Read `engine/src/repositories/kg_repo.py` (from jabi.1) for `KgRepository.list_activities`, `list_review_items`, `mark_reviewed`, `delete_node`
- Read `engine/src/api/focus.py` if it exists — otherwise this is a new file

## What To Do

### Router Setup

Create `engine/src/api/activity.py`:

```python
"""Engine activity and review queue API endpoints."""
from fastapi import APIRouter, HTTPException
from pydantic import BaseModel

from ..db import get_pool
from ..repositories.kg_repo import KgRepository

router = APIRouter(prefix="/focuses")
```

## Endpoints

### 1. GET /focuses/{focus_id}/activity

List activity log entries, paginated, newest first.

```python
@router.get("/{focus_id}/activity")
async def list_activity(focus_id: str, limit: int = 50, offset: int = 0):
    """List engine activity log entries for a focus."""
    pool = get_pool()
    if not pool:
        raise HTTPException(status_code=503, detail="Database not available")
    repo = KgRepository(pool)
    activities = await repo.list_activities(focus_id, limit=limit, offset=offset)
    return {
        "activities": activities,
        "limit": limit,
        "offset": offset,
        "count": len(activities),
    }
```

**Response shape:**
```json
{
  "activities": [
    {
      "id": "uuid",
      "focus_id": "focus-123",
      "kind": "cycle_complete",
      "message": "Cycle 3: 5 claims, 12 sources",
      "detail": {"cycle": 3, "working_model": {...}},
      "cycle_id": 3,
      "created_at": "2026-03-26T12:00:00Z"
    }
  ],
  "limit": 50,
  "offset": 0,
  "count": 15
}
```

### 2. GET /focuses/{focus_id}/activity/review

Items needing review (engine-created nodes not yet reviewed).

```python
@router.get("/{focus_id}/activity/review")
async def list_review_items(focus_id: str):
    """List engine-created nodes needing review."""
    pool = get_pool()
    if not pool:
        raise HTTPException(status_code=503, detail="Database not available")
    repo = KgRepository(pool)
    items = await repo.list_review_items(focus_id)
    return {
        "items": items,
        "count": len(items),
    }
```

**Response shape:**
```json
{
  "items": [
    {
      "id": "node-uuid",
      "focus_id": "focus-123",
      "label": "Climate change increases flood frequency",
      "node_type": "claim",
      "confidence_score": 0.65,
      "provenance_type": "engine",
      "provenance_id": "3",
      "metadata": {},
      "created_at": "2026-03-26T12:00:00Z",
      "updated_at": "2026-03-26T12:00:00Z"
    }
  ],
  "count": 3
}
```

### 3. POST /focuses/{focus_id}/activity/{activity_id}/review

Mark an engine-created node as reviewed (accept or reject).

```python
class ReviewAction(BaseModel):
    action: str  # "accept" or "reject"


@router.post("/{focus_id}/activity/{node_id}/review")
async def review_item(focus_id: str, node_id: str, body: ReviewAction):
    """Accept or reject an engine-created node.

    - accept: Sets metadata.reviewed = true on the node
    - reject: Deletes the node from kg_nodes (cascades to edges)
    """
    if body.action not in ("accept", "reject"):
        raise HTTPException(status_code=400, detail="action must be 'accept' or 'reject'")

    pool = get_pool()
    if not pool:
        raise HTTPException(status_code=503, detail="Database not available")
    repo = KgRepository(pool)

    accepted = body.action == "accept"
    await repo.mark_reviewed(node_id, accepted=accepted)

    # Log the review action
    await repo.log_activity(
        focus_id=focus_id,
        kind="node_reviewed",
        message=f"Node {node_id} {'accepted' if accepted else 'rejected'}",
        detail={"node_id": node_id, "action": body.action},
    )

    return {"status": "ok", "action": body.action, "node_id": node_id}
```

## Router Registration

In `engine/src/api/main.py` (or wherever the FastAPI app is assembled), add:

```python
from .activity import router as activity_router
app.include_router(activity_router, prefix="/api")
```

Look for the existing pattern — e.g., find where `investigation_engine.router` is included and add next to it.

## What NOT to Do

- Do NOT add authentication/user_id scoping here — focus_id already scopes to user via the focuses table
- Do NOT create a separate `ReviewRepository` — use `KgRepository` which already has all the methods
- Do NOT use WebSocket for these endpoints — they are standard REST
- Do NOT return raw `asyncpg.Record` objects — convert to dict first (the repo already does this)
- Do NOT add a DELETE endpoint for activity log entries — activity log is append-only
- Do NOT paginate the review endpoint — review items should be few enough to return all at once

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
test -f engine/src/api/activity.py && echo "OK"
# Check endpoints exist
grep "focuses.*activity" engine/src/api/activity.py
grep "review" engine/src/api/activity.py
# Check it's registered
grep "activity" engine/src/api/main.py || grep "activity_router" engine/src/api/main.py
```
