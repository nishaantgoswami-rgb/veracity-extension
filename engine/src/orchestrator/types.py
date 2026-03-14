"""Types for investigation — re-exported from models/ for backward compat."""
from ..models.request import InvestigationDepth, InvestigationRequest
from ..models.results import ClaimResult, InvestigationPhase, InvestigationResult, SourceResult

__all__ = [
    "ClaimResult",
    "InvestigationDepth",
    "InvestigationPhase",
    "InvestigationRequest",
    "InvestigationResult",
    "SourceResult",
]
