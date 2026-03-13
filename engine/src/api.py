"""API routes for the investigation engine."""
from fastapi import APIRouter

router = APIRouter()


@router.post("/investigate")
async def start_investigation():
    """Start a new investigation. Placeholder — implemented in Veracity-9vp."""
    return {"status": "not_implemented"}
