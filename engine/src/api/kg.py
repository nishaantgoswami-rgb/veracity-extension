"""Knowledge Graph API endpoints — nodes, edges, subgraph queries, and extraction."""
import logging
import sys
from typing import Any

from fastapi import APIRouter, Header, HTTPException, Query
from pydantic import BaseModel

logger = logging.getLogger(__name__)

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


# ── Cognee extracted graph endpoint ──


class ExtractedTriplet(BaseModel):
    subject: str
    subject_type: str
    predicate: str
    object: str
    object_type: str
    confidence: float


class ExtractedGraphResponse(BaseModel):
    dataset: str
    triplet_count: int
    triplets: list[ExtractedTriplet]


@router.get("/knowledge/graph")
async def get_extracted_graph(
    dataset: str = Query(default="default", description="Dataset name to retrieve"),
    x_user_id: str = Header(default="anonymous"),
) -> ExtractedGraphResponse:
    """Retrieve entities and relationships extracted by Cognee's cognify pipeline.

    Returns the full set of triplets (subject-predicate-object) that were
    extracted from content added via the knowledge pipeline and stored in FalkorDB.
    """
    from ..knowledge.engine import get_extracted_graph as _get_graph

    try:
        triplets = await _get_graph(user_id=x_user_id, dataset_name=dataset)
    except Exception as e:
        logger.error(f"Failed to retrieve extracted graph: {e}")
        raise HTTPException(
            status_code=502,
            detail=f"Graph retrieval failed: {e}",
        ) from e

    return ExtractedGraphResponse(
        dataset=dataset,
        triplet_count=len(triplets),
        triplets=[ExtractedTriplet(**t) for t in triplets],
    )


# ── Entity extraction pipeline endpoint ──


class ExtractRequest(BaseModel):
    text: str
    user_id: str
    dataset_name: str


class ExtractedEntity(BaseModel):
    id: str
    label: str
    entity_type: str
    confidence: float


class ExtractedRelationship(BaseModel):
    from_entity: str
    to_entity: str
    relationship_type: str
    confidence: float


class ExtractResponse(BaseModel):
    entities: list[ExtractedEntity]
    relationships: list[ExtractedRelationship]


@router.post("/extract")
async def extract_entities(body: ExtractRequest) -> ExtractResponse:
    """Run the full extraction pipeline: ingest, cognify, and retrieve results.

    1. Adds the text content to Cognee for processing.
    2. Runs cognify to extract entities and relationships via NLP.
    3. Retrieves the extracted graph and returns structured entities/relationships.
    """
    from ..knowledge.engine import (
        add_content as _add_content,
        cognify as _cognify,
        get_extracted_graph as _get_graph,
    )

    try:
        await _add_content(
            text=body.text,
            user_id=body.user_id,
            dataset_name=body.dataset_name,
        )
    except Exception as e:
        logger.error(f"Failed to add content for extraction: {e}")
        raise HTTPException(
            status_code=502,
            detail=f"Content ingestion failed: {e}",
        ) from e

    try:
        await _cognify(user_id=body.user_id, dataset_name=body.dataset_name)
    except Exception as e:
        logger.error(f"Cognify failed during extraction: {e}")
        raise HTTPException(
            status_code=502,
            detail=f"NLP extraction failed: {e}",
        ) from e

    try:
        triplets = await _get_graph(
            user_id=body.user_id, dataset_name=body.dataset_name
        )
    except Exception as e:
        logger.error(f"Failed to retrieve extracted graph: {e}")
        raise HTTPException(
            status_code=502,
            detail=f"Graph retrieval failed: {e}",
        ) from e

    # Deduplicate entities from triplets (subjects and objects)
    entity_map: dict[str, ExtractedEntity] = {}
    relationships: list[ExtractedRelationship] = []

    for triplet in triplets:
        subject_id = triplet["subject"]
        if subject_id not in entity_map:
            entity_map[subject_id] = ExtractedEntity(
                id=subject_id,
                label=subject_id,
                entity_type=triplet.get("subject_type", "concept"),
                confidence=triplet.get("confidence", 1.0),
            )

        object_id = triplet["object"]
        if object_id not in entity_map:
            entity_map[object_id] = ExtractedEntity(
                id=object_id,
                label=object_id,
                entity_type=triplet.get("object_type", "concept"),
                confidence=triplet.get("confidence", 1.0),
            )

        relationships.append(
            ExtractedRelationship(
                from_entity=subject_id,
                to_entity=object_id,
                relationship_type=triplet.get("predicate", "related"),
                confidence=triplet.get("confidence", 1.0),
            )
        )

    logger.info(
        f"Extraction complete: {len(entity_map)} entities, "
        f"{len(relationships)} relationships"
    )

    return ExtractResponse(
        entities=list(entity_map.values()),
        relationships=relationships,
    )
