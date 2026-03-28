# SSE Event Streaming: Progress Events from Orchestrator to FastAPI

## Bead: Veracity-9vp.3

## Goal
Wire the orchestrator's async generator into FastAPI's SSE response so clients receive real-time progress events as the investigation proceeds. Define the event protocol, implement the FastAPI endpoint, and handle concurrent investigations.

## Files to Create
- `engine/src/events.py` — SSE event types and serialization
- `engine/src/investigation_store.py` — in-memory store for active investigations

## Files to Modify
- `engine/src/api.py` — implement the investigation endpoints
- `engine/src/main.py` — wire up orchestrator and store

## Requirements

### 1. SSE Event Types (`engine/src/events.py`)

```python
"""SSE event types for investigation progress streaming."""
import json
from enum import Enum
from pydantic import BaseModel


class SSEEventType(str, Enum):
    PHASE_START = "phase_start"
    PHASE_COMPLETE = "phase_complete"
    TOOL_CALL = "tool_call"
    TOOL_RESULT = "tool_result"
    SOURCES_FOUND = "sources_found"
    CLAIMS_EXTRACTED = "claims_extracted"
    ANALYSIS_UPDATE = "analysis_update"
    SYNTHESIS_COMPLETE = "synthesis_complete"
    COMPLETE = "complete"
    ERROR = "error"


class SSEEvent(BaseModel):
    """A single SSE event to send to the client."""
    event: SSEEventType
    data: dict

    def to_sse(self) -> str:
        """Format as SSE wire protocol."""
        return f"event: {self.event.value}\ndata: {json.dumps(self.data)}\n\n"


def orchestrator_event_to_sse(event: dict) -> SSEEvent:
    """Convert an orchestrator event dict to an SSE event."""
    event_type = event.get("event", "")

    if event_type == "phase_start":
        return SSEEvent(event=SSEEventType.PHASE_START, data={"phase": event.get("phase", "")})

    elif event_type == "tool_call":
        return SSEEvent(event=SSEEventType.TOOL_CALL, data={
            "tool": event.get("tool", ""),
            "input": event.get("input", {}),
        })

    elif event_type == "tool_result":
        tool = event.get("tool", "")
        output = event.get("output", {})

        # Detect specific tool results for higher-level events
        if tool == "search_web" and "results" in output:
            return SSEEvent(event=SSEEventType.SOURCES_FOUND, data={
                "count": len(output["results"]),
                "sources": output["results"][:5],  # send first 5 for preview
            })
        elif tool == "extract_claims" and "claims" in output:
            return SSEEvent(event=SSEEventType.CLAIMS_EXTRACTED, data={
                "count": len(output["claims"]),
                "claims": output["claims"][:5],
            })
        else:
            return SSEEvent(event=SSEEventType.TOOL_RESULT, data={
                "tool": tool,
                "summary": _summarize_output(output),
            })

    elif event_type == "complete":
        return SSEEvent(event=SSEEventType.COMPLETE, data=event.get("result", {}))

    elif event_type == "error":
        return SSEEvent(event=SSEEventType.ERROR, data={"message": event.get("message", "Unknown error")})

    else:
        return SSEEvent(event=SSEEventType.ANALYSIS_UPDATE, data=event)


def _summarize_output(output: dict) -> str:
    """Create a brief summary of tool output for the client."""
    if "success" in output:
        return "Success" if output["success"] else f"Failed: {output.get('message', '')}"
    if "results" in output:
        return f"Got {len(output['results'])} results"
    return "Processed"
```

### 2. Investigation Store (`engine/src/investigation_store.py`)

```python
"""In-memory store for active and completed investigations."""
import asyncio
from typing import Any

from .orchestrator.types import InvestigationResult


class InvestigationStore:
    """Tracks active investigations and stores results."""

    def __init__(self):
        self._results: dict[str, InvestigationResult] = {}
        self._queues: dict[str, asyncio.Queue] = {}

    def create_queue(self, investigation_id: str) -> asyncio.Queue:
        """Create an event queue for a new investigation."""
        queue: asyncio.Queue = asyncio.Queue()
        self._queues[investigation_id] = queue
        return queue

    async def publish_event(self, investigation_id: str, event: dict) -> None:
        """Publish an event to an investigation's queue."""
        queue = self._queues.get(investigation_id)
        if queue:
            await queue.put(event)

    def get_queue(self, investigation_id: str) -> asyncio.Queue | None:
        """Get the event queue for an investigation (for SSE streaming)."""
        return self._queues.get(investigation_id)

    def store_result(self, investigation_id: str, result: InvestigationResult) -> None:
        """Store a completed investigation result."""
        self._results[investigation_id] = result
        # Clean up queue
        self._queues.pop(investigation_id, None)

    def get_result(self, investigation_id: str) -> InvestigationResult | None:
        """Get a completed investigation result."""
        return self._results.get(investigation_id)

    def has_investigation(self, investigation_id: str) -> bool:
        """Check if an investigation exists (active or complete)."""
        return investigation_id in self._queues or investigation_id in self._results
```

### 3. Updated API Routes (`engine/src/api.py`)

```python
"""API routes for the investigation engine."""
import asyncio
import uuid

from fastapi import APIRouter, Header, HTTPException, Request
from fastapi.responses import StreamingResponse
from pydantic import BaseModel, Field

from .events import orchestrator_event_to_sse
from .orchestrator import InvestigationOrchestrator, InvestigationRequest, InvestigationDepth

router = APIRouter()

# These will be set by main.py lifespan
orchestrator: InvestigationOrchestrator | None = None
store = None  # InvestigationStore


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
    if orchestrator is None or store is None:
        raise HTTPException(status_code=503, detail="Orchestrator not initialized")

    investigation_id = str(uuid.uuid4())
    queue = store.create_queue(investigation_id)

    request = InvestigationRequest(
        query=body.query,
        depth=body.depth,
        user_id=x_user_id,
        investigation_id=investigation_id,
    )

    # Run investigation in background task
    async def _run():
        try:
            async for event in orchestrator.investigate(request):
                await store.publish_event(investigation_id, event)
                if event.get("event") == "complete":
                    from .orchestrator.types import InvestigationResult
                    result = InvestigationResult(**event["result"])
                    store.store_result(investigation_id, result)
        except Exception as e:
            await store.publish_event(investigation_id, {
                "event": "error", "message": str(e)
            })
        finally:
            # Signal end of stream
            await store.publish_event(investigation_id, None)

    asyncio.create_task(_run())

    return InvestigateResponseBody(investigation_id=investigation_id)


@router.get("/investigate/{investigation_id}/stream")
async def stream_investigation(
    investigation_id: str,
    x_user_id: str = Header(default="anonymous"),
):
    """SSE stream of investigation progress events."""
    if store is None:
        raise HTTPException(status_code=503, detail="Store not initialized")

    # Check if investigation has already completed
    result = store.get_result(investigation_id)
    if result is not None:
        async def _completed():
            sse = orchestrator_event_to_sse({"event": "complete", "result": result.model_dump()})
            yield sse.to_sse()
        return StreamingResponse(_completed(), media_type="text/event-stream")

    queue = store.get_queue(investigation_id)
    if queue is None:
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
    """Get a completed investigation result."""
    if store is None:
        raise HTTPException(status_code=503, detail="Store not initialized")

    result = store.get_result(investigation_id)
    if result is None:
        if store.has_investigation(investigation_id):
            return {"status": "in_progress", "investigation_id": investigation_id}
        raise HTTPException(status_code=404, detail="Investigation not found")

    return result.model_dump()
```

### 4. Updated Main (`engine/src/main.py`)

```python
"""FastAPI application entry point."""
from contextlib import asynccontextmanager

from fastapi import FastAPI

from .api import router as api_router
from .api import orchestrator as _orch_ref, store as _store_ref
from .knowledge.engine import init_cognee
from .orchestrator import InvestigationOrchestrator
from .investigation_store import InvestigationStore
import src.api as api_module


@asynccontextmanager
async def lifespan(app: FastAPI):
    """Initialize orchestrator and knowledge engine on startup."""
    await init_cognee()
    api_module.orchestrator = InvestigationOrchestrator()
    api_module.store = InvestigationStore()
    yield


app = FastAPI(
    title="Veracity Investigation Engine",
    version="0.1.0",
    description="AI-powered investigation and evidence analysis",
    lifespan=lifespan,
)

app.include_router(api_router, prefix="/api/v1")


@app.get("/health")
async def health() -> dict:
    return {"status": "ok", "service": "investigation-engine"}
```

## Acceptance Criteria
- [ ] `POST /api/v1/investigate` accepts query + depth, returns investigation_id
- [ ] `GET /api/v1/investigate/{id}/stream` returns SSE stream of progress events
- [ ] Events include: phase_start, tool_call, sources_found, claims_extracted, complete, error
- [ ] SSE response has correct headers: `Cache-Control: no-cache`, `Content-Type: text/event-stream`
- [ ] `GET /api/v1/investigate/{id}` returns completed result or in_progress status
- [ ] Investigation runs in background task (POST returns immediately)
- [ ] Multiple concurrent investigations work without interference
- [ ] `X-User-Id` header is passed through to the orchestrator
- [ ] SSE stream closes cleanly when investigation completes

## Reference
See `docs/0014-investigation-engine-cognee.md` section 4 (Phase 6) for the streaming architecture.
See `crates/api/src/routes/api/research.rs` for the existing SSE event protocol to align with.
