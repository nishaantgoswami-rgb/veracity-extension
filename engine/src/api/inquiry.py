"""Inquiry fast path API endpoint with background task persistence."""
import asyncio
import time
import uuid
from typing import TYPE_CHECKING, Any

from fastapi import APIRouter, Header, HTTPException
from fastapi.responses import StreamingResponse
from pydantic import BaseModel

if TYPE_CHECKING:
    from ..repositories.inquiry_repo import InquiryRepository

router = APIRouter()


def _get_inquiry_repo() -> "InquiryRepository | None":
    """Get InquiryRepository from api module (set during lifespan init)."""
    import sys

    api_module = sys.modules.get(__package__) or sys.modules.get("src.api")
    if api_module is None:
        return None
    return getattr(api_module, "inquiry_repo", None)


class InquiryRequest(BaseModel):
    query: str
    language: str = "en"
    inquiry_id: str | None = None


async def _run_inquiry_task(
    query: str,
    language: str,
    user_id: str,
    inquiry_id: str,
    queue: asyncio.Queue[str | None],
    conversation_history: list[dict] | None = None,
) -> None:
    """Background task: run inquiry generator and push events to queue.

    This allows the inquiry to complete even if the client disconnects.
    """
    # Import here to avoid circular imports
    from ..orchestrator.inquiry import run_inquiry

    try:
        async for event in run_inquiry(
            query=query,
            language=language,
            user_id=user_id,
            inquiry_id=inquiry_id,
            repo=_get_inquiry_repo(),
            conversation_history=conversation_history or [],
        ):
            await queue.put(event)
    except Exception as e:
        import logging

        logger = logging.getLogger(__name__)
        logger.error("Inquiry background task failed: %s", e)
    finally:
        await queue.put(None)  # sentinel


@router.post("/inquiry")
async def inquiry(
    body: InquiryRequest,
    x_user_id: str = Header(default="anonymous"),
):
    """Fast path: LLM + web search, streamed response.

    Runs in background task so it completes even if client disconnects.
    Persists to Postgres via InquiryRepository if configured.
    """
    inquiry_id = body.inquiry_id or f"inq_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    # Load conversation history for follow-ups
    conversation_history: list[dict] = []
    if body.inquiry_id:
        repo = _get_inquiry_repo()
        if repo:
            try:
                messages = await repo.get_messages(body.inquiry_id, x_user_id)
                conversation_history = messages
            except Exception:
                pass  # Graceful degradation — run without history

    queue: asyncio.Queue[str | None] = asyncio.Queue()

    # Spawn background task that runs the inquiry generator
    asyncio.create_task(
        _run_inquiry_task(
            query=body.query,
            language=body.language,
            user_id=x_user_id,
            inquiry_id=inquiry_id,
            conversation_history=conversation_history,
            queue=queue,
        )
    )

    async def _stream():
        while True:
            event = await queue.get()
            if event is None:
                break
            yield event

    return StreamingResponse(
        _stream(),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )


@router.get("/inquiries")
async def list_inquiries(
    x_user_id: str = Header(default="anonymous"),
    limit: int = 30,
    offset: int = 0,
) -> list[dict[str, Any]]:
    """List all inquiries for a user, ordered by updated_at descending."""
    repo = _get_inquiry_repo()
    if repo is None:
        return []
    return await repo.list_inquiries(x_user_id, limit, offset)


@router.get("/inquiries/{inquiry_id}")
async def get_inquiry(
    inquiry_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Get a single inquiry with its messages."""
    repo = _get_inquiry_repo()
    if repo is None:
        raise HTTPException(status_code=404, detail="Persistence not configured")
    inquiry = await repo.get_inquiry(inquiry_id, x_user_id)
    if not inquiry:
        raise HTTPException(status_code=404, detail="Inquiry not found")
    messages = await repo.get_messages(inquiry_id, x_user_id)
    return {**inquiry, "messages": messages}


@router.delete("/inquiries/{inquiry_id}")
async def delete_inquiry(
    inquiry_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, str]:
    """Delete an inquiry and its messages (CASCADE)."""
    repo = _get_inquiry_repo()
    if repo is None:
        raise HTTPException(status_code=404, detail="Persistence not configured")
    deleted = await repo.delete_inquiry(inquiry_id, x_user_id)
    if not deleted:
        raise HTTPException(status_code=404, detail="Inquiry not found")
    return {"status": "deleted"}
