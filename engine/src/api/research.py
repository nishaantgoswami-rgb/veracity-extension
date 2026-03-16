"""Research pipeline API endpoint."""
import json
import logging
import time
import uuid
from collections.abc import AsyncGenerator
from fastapi import APIRouter, Header
from fastapi.responses import StreamingResponse
from pydantic import BaseModel

from ..orchestrator.research import run_research_pipeline

logger = logging.getLogger(__name__)

router = APIRouter()


class ResearchRequest(BaseModel):
    query: str
    workspace_id: str | None = None
    existing_claims: list[dict] | None = None  # Claims from workspace KG
    user_id: str | None = None
    language: str = "en"


@router.post("/research")
async def research(
    request: ResearchRequest,
    x_user_id: str = Header(default="anonymous"),
):
    """Research pipeline: decompose, parallel evidence, cross-reference, synthesize."""
    user_id = request.user_id or x_user_id
    
    logger.info(
        "Research pipeline started: query=%s, workspace_id=%s, user_id=%s",
        request.query[:100],
        request.workspace_id,
        user_id,
    )
    
    return StreamingResponse(
        run_research_pipeline(
            query=request.query,
            workspace_id=request.workspace_id,
            existing_claims=request.existing_claims or [],
            user_id=user_id,
            language=request.language,
        ),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )
