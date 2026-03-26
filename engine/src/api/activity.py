"""Engine activity and review queue API endpoints."""
from fastapi import APIRouter, HTTPException
from pydantic import BaseModel

from ..db import get_pool
from ..repositories.kg_repo import KgRepository

router = APIRouter(prefix="/focuses")


@router.get("/{focus_id}/activity")
async def list_activity(focus_id: str, limit: int = 50, offset: int = 0):
    """List engine activity log entries for a focus."""
    try:
        pool = get_pool()
    except RuntimeError:
        raise HTTPException(status_code=503, detail="Database not available")
    repo = KgRepository(pool)
    activities = await repo.list_activities(focus_id, limit=limit, offset=offset)
    return {
        "activities": activities,
        "limit": limit,
        "offset": offset,
        "count": len(activities),
    }


@router.get("/{focus_id}/activity/review")
async def list_review_items(focus_id: str):
    """List engine-created nodes needing review."""
    try:
        pool = get_pool()
    except RuntimeError:
        raise HTTPException(status_code=503, detail="Database not available")
    repo = KgRepository(pool)
    items = await repo.list_review_items(focus_id)
    return {
        "items": items,
        "count": len(items),
    }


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

    try:
        pool = get_pool()
    except RuntimeError:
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
