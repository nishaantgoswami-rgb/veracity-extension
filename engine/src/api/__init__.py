"""API routes for the investigation engine."""
import asyncio
import uuid
from typing import TYPE_CHECKING

from fastapi import APIRouter, Header, HTTPException
from fastapi.responses import StreamingResponse
from pydantic import BaseModel

from ..events import orchestrator_event_to_sse
from ..investigation_store import InvestigationStore
from ..models.request import InvestigationDepth, InvestigationRequest
from ..models.results import InvestigationResult
from ..orchestrator.investigation import InvestigationRunner
from .focus import router as focus_router
from .kg import router as kg_router
from .inquiry import router as inquiry_router
from .investigation_engine import router as investigation_engine_router
from .activity import router as activity_router
from .research import router as research_router
from ..provenance.routes import router as provenance_router
from ..theory.routes import router as theory_router

if TYPE_CHECKING:
    from ..repositories.focus_repo import FocusRepository
    from ..repositories.inquiry_repo import InquiryRepository
    from ..repositories.kg_repo import KgRepository

router = APIRouter()

# Include inquiry fast path router
router.include_router(inquiry_router)

# Include research pipeline router
router.include_router(research_router)

# Include researcher engine router
router.include_router(investigation_engine_router)

# Include focus CRUD router
router.include_router(focus_router)

# Include KG router
router.include_router(kg_router)

# Include activity/review router
router.include_router(activity_router)

# Include provenance tracing router
router.include_router(provenance_router)

# Include theory CRUD and comparison router
router.include_router(theory_router)

# These will be set by main.py lifespan
runner: InvestigationRunner | None = None
store: InvestigationStore | None = None
inquiry_repo: "InquiryRepository | None" = None
focus_repo: "FocusRepository | None" = None
kg_repo: "KgRepository | None" = None


class InvestigateRequestBody(BaseModel):
    query: str
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION


class InvestigateResponseBody(BaseModel):
    investigation_id: str
    status: str = "started"


@router.post("/investigate", response_model=InvestigateResponseBody)
async def start_investigation(
    body: InvestigateRequestBody,
    x_user_id: str = Header(default="anonymous"),
):
    """Start a new investigation. Returns an investigation ID for streaming."""
    global runner, store
    if runner is None or store is None:
        raise HTTPException(status_code=503, detail="Runner not initialized")

    investigation_id = str(uuid.uuid4())
    depth_str = body.depth.value if hasattr(body.depth, "value") else str(body.depth)

    await store.create_investigation(
        investigation_id=investigation_id,
        user_id=x_user_id,
        query=body.query,
        depth=depth_str,
        inquiry_id=None,
    )

    request = InvestigationRequest(
        query=body.query,
        depth=body.depth,
        user_id=x_user_id,
        investigation_id=investigation_id,
    )

    # Run investigation in background task
    async def _run() -> None:
        try:
            async for event in runner.run(request):
                await store.publish_event(investigation_id, event)
                if event.get("event") == "complete":
                    result_data = event.get("result", {})
                    result = InvestigationResult(**result_data)
                    # Sentinel must be published before store_result removes the queue
                    await store.publish_event(investigation_id, None)
                    store.store_result(investigation_id, result)
                    return
        except Exception as e:
            await store.publish_event(
                investigation_id,
                {"event": "error", "message": str(e)},
            )
            await store.publish_event(investigation_id, None)

    asyncio.create_task(_run())

    return InvestigateResponseBody(investigation_id=investigation_id)


@router.get("/investigate/{investigation_id}/stream")
async def stream_investigation(
    investigation_id: str,
    x_user_id: str = Header(default="anonymous"),
):
    """SSE stream of investigation progress events."""
    global runner, store
    if store is None:
        raise HTTPException(status_code=503, detail="Store not initialized")

    # Check if investigation has already completed
    result = store.get_result(investigation_id)
    if result is not None:
        async def _completed():
            sse = orchestrator_event_to_sse(
                {"event": "complete", "result": result.model_dump()}
            )
            yield sse.to_sse()

        return StreamingResponse(_completed(), media_type="text/event-stream")

    queue = store.get_queue(investigation_id)
    if queue is None:
        if store.has_investigation(investigation_id):
            # Investigation completed but result was cleared
            raise HTTPException(
                status_code=404, detail="Investigation not found"
            )
        raise HTTPException(status_code=404, detail="Investigation not found")

    async def _stream():
        while True:
            event = await queue.get()
            if event is None:
                break  # End of stream
            sse = orchestrator_event_to_sse(event)
            yield sse.to_sse()

    return StreamingResponse(
        _stream(),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",  # disable nginx buffering
        },
    )


@router.get("/investigate/{investigation_id}")
async def get_investigation(
    investigation_id: str,
    x_user_id: str = Header(default="anonymous"),
):
    """Get a completed investigation result (in-memory or DB fallback)."""
    global store
    if store is None:
        raise HTTPException(status_code=503, detail="Store not initialized")

    result = await store.get_result_async(investigation_id)
    if result is None:
        if store.has_investigation(investigation_id):
            return {"status": "in_progress", "investigation_id": investigation_id}
        raise HTTPException(status_code=404, detail="Investigation not found")

    return result.model_dump()
