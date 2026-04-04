"""FastAPI router for provenance tracing endpoints."""
import logging

from fastapi import APIRouter, Header, HTTPException
from pydantic import BaseModel, Field

from .models import ProvenanceDAG
from .tracer import ProvenanceTracer

logger = logging.getLogger(__name__)

router = APIRouter()


class TraceProvenanceRequest(BaseModel):
    claim_id: str
    claim_text: str
    source_urls: list[str]
    max_depth: int = Field(default=4, ge=1, le=6)
    max_fetches: int = Field(default=20, ge=1, le=50)


@router.post(
    "/investigation/{investigation_id}/provenance/trace",
    response_model=ProvenanceDAG,
)
async def trace_provenance(
    investigation_id: str,
    body: TraceProvenanceRequest,
    x_user_id: str = Header(default="anonymous"),
) -> ProvenanceDAG:
    """Trace the provenance of a claim by following citation links breadth-first.

    Builds a ProvenanceDAG starting from the given source URLs, recursively
    following citations back toward primary sources.
    """
    if not body.source_urls:
        raise HTTPException(
            status_code=422,
            detail="source_urls must not be empty",
        )

    logger.info(
        "Provenance trace started: investigation_id=%s claim_id=%s user=%s urls=%d max_depth=%d max_fetches=%d",
        investigation_id,
        body.claim_id,
        x_user_id,
        len(body.source_urls),
        body.max_depth,
        body.max_fetches,
    )

    try:
        tracer = ProvenanceTracer(max_depth=body.max_depth, max_fetches=body.max_fetches)
        dag = await tracer.trace(
            claim_id=body.claim_id,
            claim_text=body.claim_text,
            source_urls=body.source_urls,
        )
    except Exception as exc:
        logger.exception(
            "Provenance trace failed: investigation_id=%s claim_id=%s error=%s",
            investigation_id,
            body.claim_id,
            exc,
        )
        raise HTTPException(
            status_code=500,
            detail="Provenance trace failed. Check server logs for details.",
        ) from exc

    logger.info(
        "Provenance trace complete: investigation_id=%s claim_id=%s nodes=%d edges=%d",
        investigation_id,
        body.claim_id,
        len(dag.nodes),
        len(dag.edges),
    )
    return dag


@router.get(
    "/investigation/{investigation_id}/provenance/{claim_id}",
    response_model=ProvenanceDAG,
)
async def get_provenance(
    investigation_id: str,
    claim_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> ProvenanceDAG:
    """Return a cached ProvenanceDAG for the given claim.

    TODO: Implement caching once the Rust API proxy layer is built.
          The cache lookup and storage will be handled there; this stub
          always returns 404 until that layer exists.
    """
    raise HTTPException(
        status_code=404,
        detail="Provenance cache not yet implemented — run POST /provenance/trace to generate",
    )
