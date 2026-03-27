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


def _get_inquiry_repo():
    """Get InquiryRepository from api module (set during lifespan init)."""
    api_module = sys.modules.get(__package__) or sys.modules.get("src.api")
    if api_module is None:
        return None
    return getattr(api_module, "inquiry_repo", None)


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


@router.get("/focuses/{focus_id}/inquiries")
async def list_focus_inquiries(
    focus_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> list[dict[str, Any]]:
    """List inquiries linked to a focus."""
    repo = _get_focus_repo()
    if repo is None:
        return []
    focus = await repo.get_focus(focus_id, x_user_id)
    if not focus:
        raise HTTPException(status_code=404, detail="Focus not found")
    return await repo.get_linked_inquiries(focus_id, x_user_id)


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
    # Ensure inquiry exists in Postgres (may only exist in client localStorage)
    try:
        inquiry_repo = _get_inquiry_repo()
        if inquiry_repo:
            existing = await inquiry_repo.get_inquiry(inquiry_id, x_user_id)
            if not existing:
                await inquiry_repo.create_inquiry(
                    inquiry_id, x_user_id, query="(linked from focus)", language="en"
                )
    except Exception:
        pass  # Best-effort — link may still work if FK is soft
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
