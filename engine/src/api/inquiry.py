"""Inquiry fast path API endpoint."""
from fastapi import APIRouter, Header
from fastapi.responses import StreamingResponse
from pydantic import BaseModel

from ..db import get_pool
from ..orchestrator.inquiry import run_inquiry
from ..repositories import InquiryRepository

router = APIRouter()


class InquiryRequest(BaseModel):
    query: str
    language: str = "en"


def _get_repo() -> InquiryRepository | None:
    """Get InquiryRepository instance with graceful degradation if pool is not initialized."""
    try:
        pool = get_pool()
        return InquiryRepository(pool)
    except RuntimeError:
        # Pool not initialized (postgres_url not configured) — graceful degradation
        return None


@router.post("/inquiry")
async def inquiry(
    body: InquiryRequest,
    x_user_id: str = Header(default="anonymous"),
):
    """Fast path: LLM + web search, streamed response."""
    repo = _get_repo()
    return StreamingResponse(
        run_inquiry(
            query=body.query,
            language=body.language,
            user_id=x_user_id,
            repo=repo,
        ),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )
