"""Inquiry fast path API endpoint."""
import asyncio
from fastapi import APIRouter, Header, HTTPException
from fastapi.responses import StreamingResponse
from pydantic import BaseModel

from ..orchestrator.inquiry import run_inquiry

router = APIRouter()


class InquiryRequest(BaseModel):
    query: str
    language: str = "en"


@router.post("/inquiry")
async def inquiry(
    body: InquiryRequest,
    x_user_id: str = Header(default="anonymous"),
):
    """Fast path: LLM + web search, streamed response."""
    return StreamingResponse(
        run_inquiry(
            query=body.query,
            language=body.language,
            user_id=x_user_id,
        ),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )
