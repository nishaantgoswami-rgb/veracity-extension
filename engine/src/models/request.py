"""Request models for investigation engine."""
from enum import StrEnum

from pydantic import BaseModel


class InvestigationDepth(StrEnum):
    QUICK_CHECK = "quick_check"
    INVESTIGATION = "investigation"
    DEEP = "deep"


class InvestigationRequest(BaseModel):
    query: str
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION
    user_id: str = ""
    investigation_id: str = ""  # assigned by the API layer
    timezone: str = ""  # e.g. "Asia/Kolkata"
    language: str = ""  # e.g. "en-US"
