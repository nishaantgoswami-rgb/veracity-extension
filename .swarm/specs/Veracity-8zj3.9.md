# 8zj3.9 — API endpoints: KG read/write

## Target File

Create `engine/src/api/kg.py`

## Reference

Read these files to match exact patterns:
- `engine/src/api/inquiry.py` — endpoint style, Header usage
- `engine/src/api/focus.py` (created in 8zj3.8) — repo getter pattern
- `engine/src/api/__init__.py` — router registration

## What To Do

### Exact Code to Write for `engine/src/api/kg.py`

```python
"""Knowledge Graph API endpoints — nodes, edges, and subgraph queries."""
import sys
from typing import Any

from fastapi import APIRouter, Header, HTTPException, Query
from pydantic import BaseModel

router = APIRouter()


def _get_kg_repo():
    """Get KgRepository from api module (set during lifespan init)."""
    api_module = sys.modules.get(__package__) or sys.modules.get("src.api")
    if api_module is None:
        return None
    return getattr(api_module, "kg_repo", None)


def _get_focus_repo():
    """Get FocusRepository for ownership checks."""
    api_module = sys.modules.get(__package__) or sys.modules.get("src.api")
    if api_module is None:
        return None
    return getattr(api_module, "focus_repo", None)


async def _verify_focus_ownership(focus_id: str, user_id: str) -> None:
    """Verify the user owns the focus. Raises 404 if not found."""
    focus_repo = _get_focus_repo()
    if focus_repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    focus = await focus_repo.get_focus(focus_id, user_id)
    if not focus:
        raise HTTPException(status_code=404, detail="Focus not found")


class CreateNodeRequest(BaseModel):
    label: str
    node_type: str  # entity/concept/claim/source/event
    display_name: str | None = None
    confidence_score: float = 0.5
    confidence_level: str = "low"
    provenance_type: str = "engine"
    provenance_id: str | None = None
    metadata: dict[str, Any] | None = None


class UpdateNodeRequest(BaseModel):
    label: str | None = None
    display_name: str | None = None
    confidence_score: float | None = None
    confidence_level: str | None = None
    metadata: dict[str, Any] | None = None


class CreateEdgeRequest(BaseModel):
    from_node_id: str
    to_node_id: str
    relationship_type: str
    label: str | None = None
    confidence_score: float = 0.5
    provenance_type: str = "engine"
    provenance_id: str | None = None


# ── Node endpoints ──


@router.get("/focuses/{focus_id}/kg/nodes")
async def list_nodes(
    focus_id: str,
    x_user_id: str = Header(default="anonymous"),
    node_type: str | None = None,
    limit: int = 100,
    offset: int = 0,
) -> list[dict[str, Any]]:
    """List KG nodes for a focus, optionally filtered by node_type."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        return []
    return await repo.list_nodes_by_focus(
        focus_id, node_type=node_type, limit=limit, offset=offset
    )


@router.get("/focuses/{focus_id}/kg/nodes/{node_id}")
async def get_node(
    focus_id: str,
    node_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Get a KG node with its connected edges."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    node = await repo.get_node_with_edges(node_id, focus_id)
    if not node:
        raise HTTPException(status_code=404, detail="Node not found")
    return node


@router.post("/focuses/{focus_id}/kg/nodes")
async def create_node(
    focus_id: str,
    body: CreateNodeRequest,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Create a new KG node."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    return await repo.create_node(
        focus_id=focus_id,
        label=body.label,
        node_type=body.node_type,
        display_name=body.display_name,
        confidence_score=body.confidence_score,
        confidence_level=body.confidence_level,
        provenance_type=body.provenance_type,
        provenance_id=body.provenance_id,
        metadata=body.metadata,
    )


@router.put("/focuses/{focus_id}/kg/nodes/{node_id}")
async def update_node(
    focus_id: str,
    node_id: str,
    body: UpdateNodeRequest,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Update a KG node (confidence, metadata, etc.)."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    updated = await repo.update_node(
        node_id=node_id,
        focus_id=focus_id,
        label=body.label,
        display_name=body.display_name,
        confidence_score=body.confidence_score,
        confidence_level=body.confidence_level,
        metadata=body.metadata,
    )
    if not updated:
        raise HTTPException(status_code=404, detail="Node not found")
    return updated


@router.delete("/focuses/{focus_id}/kg/nodes/{node_id}")
async def delete_node(
    focus_id: str,
    node_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, str]:
    """Delete a KG node and its connected edges (CASCADE)."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    deleted = await repo.delete_node(node_id, focus_id)
    if not deleted:
        raise HTTPException(status_code=404, detail="Node not found")
    return {"status": "deleted"}


# ── Edge endpoints ──


@router.get("/focuses/{focus_id}/kg/edges")
async def list_edges(
    focus_id: str,
    x_user_id: str = Header(default="anonymous"),
    limit: int = 500,
    offset: int = 0,
) -> list[dict[str, Any]]:
    """List KG edges for a focus."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        return []
    return await repo.list_edges_by_focus(focus_id, limit=limit, offset=offset)


@router.post("/focuses/{focus_id}/kg/edges")
async def create_edge(
    focus_id: str,
    body: CreateEdgeRequest,
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Create a new KG edge between two nodes."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    return await repo.create_edge(
        focus_id=focus_id,
        from_node_id=body.from_node_id,
        to_node_id=body.to_node_id,
        relationship_type=body.relationship_type,
        label=body.label,
        confidence_score=body.confidence_score,
        provenance_type=body.provenance_type,
        provenance_id=body.provenance_id,
    )


# ── Subgraph endpoint ──


@router.get("/focuses/{focus_id}/kg/subgraph")
async def get_subgraph(
    focus_id: str,
    center: str = Query(..., description="Center node ID"),
    hops: int = Query(default=2, ge=1, le=5, description="Number of hops from center"),
    x_user_id: str = Header(default="anonymous"),
) -> dict[str, Any]:
    """Get a local subgraph centered on a node with N-hop neighbors."""
    await _verify_focus_ownership(focus_id, x_user_id)
    repo = _get_kg_repo()
    if repo is None:
        raise HTTPException(status_code=503, detail="Persistence not configured")
    return await repo.get_subgraph(focus_id, center, hops=hops)
```

## Update `engine/src/api/__init__.py`

Find:

```python
from .focus import router as focus_router
```

Add after:

```python
from .kg import router as kg_router
```

Find:

```python
# Include focus CRUD router
router.include_router(focus_router)
```

Add after:

```python
# Include KG router
router.include_router(kg_router)
```

Add the `kg_repo` module-level variable. Find:

```python
focus_repo: "FocusRepository | None" = None
```

Add after:

```python
kg_repo: "KgRepository | None" = None
```

Update the TYPE_CHECKING block. Find:

```python
if TYPE_CHECKING:
    from ..repositories.focus_repo import FocusRepository
    from ..repositories.inquiry_repo import InquiryRepository
```

Replace with:

```python
if TYPE_CHECKING:
    from ..repositories.focus_repo import FocusRepository
    from ..repositories.inquiry_repo import InquiryRepository
    from ..repositories.kg_repo import KgRepository
```

## Update `engine/src/main.py`

Find:

```python
            api_module.focus_repo = FocusRepository(pool)
```

Add after:

```python
            from .repositories.kg_repo import KgRepository
            api_module.kg_repo = KgRepository(pool)
```

Find each place where `api_module.focus_repo = None` is set, and add after:

```python
            api_module.kg_repo = None
```

## What NOT to Do

- Do NOT add authentication middleware — use `x_user_id` header
- Do NOT add a DELETE endpoint for edges by individual edge ID (only via bulk node delete) — wait, actually DO add it. The spec says list + create for edges, but we need delete too for cleanup. The `delete_edge` method exists in the repo. Add it if not already present.
- Actually: DO NOT add an individual edge delete endpoint. The spec says: "GET edges, POST edge, GET subgraph". If the agent wants to add DELETE edge, that's fine, but it's not required.
- Do NOT skip the `_verify_focus_ownership` check — every endpoint must verify ownership
- Do NOT add batch endpoints (POST multiple nodes/edges at once) — single operations only for Phase 1
- Do NOT import `Query` from wrong module — it's `from fastapi import Query`

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/engine
python -c "from src.api.kg import router; print('Routes:', [r.path for r in router.routes])"
grep "kg_router" src/api/__init__.py
grep "kg_repo" src/main.py
```
