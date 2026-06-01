"""Investigation Engine API endpoints for Researcher Engine control."""
from fastapi import APIRouter, Header, HTTPException
from fastapi.responses import StreamingResponse
from pydantic import BaseModel
from typing import Any

from ..config import settings
from ..db import get_pool
from ..orchestrator.engine_registry import EngineRegistry
from ..repositories.focus_repo import FocusRepository
from ..repositories.kg_repo import KgRepository

router = APIRouter(prefix="/investigation")


class ContextMetadata(BaseModel):
    """Promoted context metadata for investigation workspaces."""
    query: str | None = None
    summary_seed: str | None = None
    source_refs: list[str] = []
    artifact_refs: list[str] = []
    origin_kind: str | None = None
    origin_session_id: str | None = None
    origin_inquiry_id: str | None = None


class StartEngineRequest(BaseModel):
    """Canonical start request per ADR-0019 and investigation engine contract."""
    workspace_id: str
    initial_kg: dict[str, Any] | None = None
    initial_model: dict[str, Any] | None = None
    context_metadata: ContextMetadata | None = None
    poll_interval: int = settings.researcher_poll_interval


@router.post("/{workspace_id}/start")
async def start_engine(
    workspace_id: str,
    request: StartEngineRequest,
    x_user_id: str = Header(default="anonymous"),
):
    """Start a researcher engine for an investigation workspace.
    
    Accepts the canonical promoted seed context per investigation-engine-integration-contract:
    - workspace_id: canonical workspace identifier
    - initial_kg: optional initial knowledge graph seed
    - initial_model: optional initial working model seed  
    - context_metadata: promoted context metadata (query, sources, artifacts, origin)
    """
    # Extract context metadata for engine seeding
    context = request.context_metadata
    context_query = context.query if context else None
    context_sources = context.source_refs if context else []

    # Get pool with graceful degradation if DB not initialized
    kg_repo = None
    try:
        pool = get_pool()
        kg_repo = KgRepository(pool)
        # The investigation's focus_id IS its workspace_id, and kg_nodes/kg_edges
        # FK to focuses(id). Ensure a backing focuses row exists before the engine
        # can persist any KG, otherwise every write violates the FK (C1, Veracity-q4pj).
        await FocusRepository(pool).ensure_focus(
            focus_id=workspace_id,
            user_id=x_user_id,
            type="investigation",
            title=context_query or "Investigation Workspace",
        )
    except RuntimeError:
        pass  # DB not initialized, engine will run without persistence

    engine = EngineRegistry.start(
        workspace_id,
        initial_kg=request.initial_kg,
        initial_model=request.initial_model,
        poll_interval=request.poll_interval,
        kg_repo=kg_repo,
        focus_id=workspace_id,
        user_id=x_user_id,
        initial_query=context_query,
        initial_sources=context_sources,
    )
    return {"status": "started", "workspace_id": workspace_id}


@router.post("/{workspace_id}/pause")
async def pause_engine(workspace_id: str):
    """Pause a running researcher engine."""
    if not EngineRegistry.pause(workspace_id):
        raise HTTPException(status_code=404, detail="No engine running for this workspace")
    return {"status": "paused", "workspace_id": workspace_id}


@router.post("/{workspace_id}/resume")
async def resume_engine(workspace_id: str):
    """Resume a paused researcher engine."""
    if not EngineRegistry.resume(workspace_id):
        raise HTTPException(status_code=404, detail="No engine found for this workspace")
    return {"status": "resumed", "workspace_id": workspace_id}


@router.post("/{workspace_id}/stop")
async def stop_engine(workspace_id: str):
    """Stop a researcher engine."""
    if not EngineRegistry.stop(workspace_id):
        raise HTTPException(status_code=404, detail="No engine found for this workspace")
    return {"status": "stopped", "workspace_id": workspace_id}


@router.get("/{workspace_id}/stream")
async def stream_engine(workspace_id: str):
    """Stream researcher engine events via SSE."""
    engine = EngineRegistry.get(workspace_id)
    if not engine:
        raise HTTPException(status_code=404, detail="No engine running for this workspace")
    
    return StreamingResponse(
        engine.stream_events(),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )


@router.get("/{workspace_id}/status")
async def engine_status(workspace_id: str):
    """Get the status of a researcher engine."""
    engine = EngineRegistry.get(workspace_id)
    if not engine:
        return {"status": "not_running", "workspace_id": workspace_id}
    return {
        "status": engine.state.value,
        "workspace_id": workspace_id,
        "cycle_count": engine._cycle_count,
        "knowledge_graph": {
            "claims": len(engine._knowledge_graph.get("claims", [])),
            "evidence": len(engine._knowledge_graph.get("evidence", [])),
            "sources": len(engine._knowledge_graph.get("sources", [])),
            "connections": len(engine._knowledge_graph.get("connections", [])),
        },
        "working_model": engine._working_model,
    }


@router.get("/engines")
async def list_engines():
    """List all active researcher engines."""
    return {"engines": EngineRegistry.list_engines()}
