"""FastAPI router for working theory CRUD and comparison endpoints."""
import logging

from fastapi import APIRouter, Header, HTTPException
from pydantic import BaseModel, Field

from .manager import TheoryComparison, TheoryManager
from ..models.theory import WorkingTheory

logger = logging.getLogger(__name__)

router = APIRouter()


class CreateTheoryRequest(BaseModel):
    statement: str
    summary: str = ""


class UpdateTheoryRequest(BaseModel):
    action: str  # "dismiss", "merge", "split", "link_evidence", "unlink_evidence"
    target_theory_id: str | None = None  # for merge
    statement_a: str | None = None       # for split
    statement_b: str | None = None       # for split
    claim_id: str | None = None          # for link/unlink
    relationship: str | None = None      # for link
    strength: float = Field(default=1.0, ge=0.0, le=1.0)  # for link


@router.get(
    "/investigation/{investigation_id}/theories",
    response_model=list[WorkingTheory],
)
async def list_theories(
    investigation_id: str,
    x_user_id: str = Header(default="anonymous"),
) -> list[WorkingTheory]:
    """List active theories for an investigation.

    TODO: Implement once a theory persistence store exists. For now returns
          an empty list to establish the API contract. The store will need
          to filter to ACTIVE status theories for this investigation.
    """
    logger.info(
        "List theories: investigation_id=%s user=%s",
        investigation_id,
        x_user_id,
    )
    # TODO: Query a theory store for ACTIVE theories in this investigation.
    return []


@router.post(
    "/investigation/{investigation_id}/theories",
    response_model=WorkingTheory,
    status_code=201,
)
async def create_theory(
    investigation_id: str,
    body: CreateTheoryRequest,
    x_user_id: str = Header(default="anonymous"),
) -> WorkingTheory:
    """Create a new user-authored working theory for an investigation."""
    logger.info(
        "Create theory: investigation_id=%s user=%s statement_len=%d",
        investigation_id,
        x_user_id,
        len(body.statement),
    )

    try:
        manager = TheoryManager(investigation_id=investigation_id)
        theory = manager.create_user_theory(
            statement=body.statement,
            summary=body.summary,
            user_id=x_user_id,
        )
    except Exception as exc:
        logger.exception(
            "Create theory failed: investigation_id=%s user=%s error=%s",
            investigation_id,
            x_user_id,
            exc,
        )
        raise HTTPException(
            status_code=500,
            detail="Failed to create theory. Check server logs for details.",
        ) from exc

    logger.info(
        "Theory created: investigation_id=%s user=%s theory_id=%s",
        investigation_id,
        x_user_id,
        theory.id,
    )
    return theory


@router.put(
    "/investigation/{investigation_id}/theories/{theory_id}",
    response_model=WorkingTheory,
)
async def update_theory(
    investigation_id: str,
    theory_id: str,
    body: UpdateTheoryRequest,
    x_user_id: str = Header(default="anonymous"),
) -> WorkingTheory:
    """Update a working theory via a named action.

    Supported actions: "dismiss", "merge", "split", "link_evidence", "unlink_evidence".

    TODO: All actions require a theory persistence store to look up the theory
          by theory_id. Implement once the store is available.
    """
    logger.info(
        "Update theory: investigation_id=%s theory_id=%s action=%s user=%s",
        investigation_id,
        theory_id,
        body.action,
        x_user_id,
    )

    valid_actions = {"dismiss", "merge", "split", "link_evidence", "unlink_evidence"}
    if body.action not in valid_actions:
        raise HTTPException(
            status_code=422,
            detail=f"Unknown action '{body.action}'. Must be one of: {', '.join(sorted(valid_actions))}",
        )

    # TODO: Look up theory by theory_id from persistence store, then dispatch
    #       to TheoryManager methods (dismiss_theory, merge_theories, split_theory,
    #       link_evidence, unlink_evidence), then persist updated theory.
    raise HTTPException(
        status_code=501,
        detail="Theory update actions require a theory persistence store, which is not yet implemented.",
    )


@router.get(
    "/investigation/{investigation_id}/theories/compare",
    response_model=TheoryComparison,
)
async def compare_theories(
    investigation_id: str,
    a: str,
    b: str,
    x_user_id: str = Header(default="anonymous"),
) -> TheoryComparison:
    """Compare two theories side-by-side via structural evidence diffing.

    Query params:
    - a: theory_id of the first theory
    - b: theory_id of the second theory

    TODO: Requires a theory persistence store to look up theories by ID.
          Implement once the store is available.
    """
    logger.info(
        "Compare theories: investigation_id=%s theory_a=%s theory_b=%s user=%s",
        investigation_id,
        a,
        b,
        x_user_id,
    )

    # TODO: Look up theory_a (id=a) and theory_b (id=b) from persistence store,
    #       then call TheoryManager.compare_theories(theory_a, theory_b).
    raise HTTPException(
        status_code=501,
        detail="Theory comparison requires a theory persistence store, which is not yet implemented.",
    )
