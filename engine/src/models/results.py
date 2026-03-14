"""Investigation result models — output contract."""
from enum import StrEnum

from pydantic import BaseModel, Field

from .request import InvestigationDepth


class InvestigationPhase(StrEnum):
    DECOMPOSE = "decompose"
    SEARCH = "search"
    EXTRACT = "extract"
    ANALYZE = "analyze"
    SYNTHESIZE = "synthesize"
    COMPLETE = "complete"


class ClaimResult(BaseModel):
    text: str
    status: str
    confidence: float = 0.5
    evidence: list[dict] = Field(default_factory=list)


class SourceResult(BaseModel):
    url: str
    title: str
    source_type: str
    credibility_indicators: dict = Field(default_factory=dict)


class InvestigationResult(BaseModel):
    investigation_id: str
    query: str
    summary: str = ""
    claims: list[ClaimResult] = Field(default_factory=list)
    sources: list[SourceResult] = Field(default_factory=list)
    narratives: list[dict] = Field(default_factory=list)
    timeline: list[dict] = Field(default_factory=list)
    gaps: list[str] = Field(default_factory=list)
    follow_up_questions: list[str] = Field(default_factory=list)
    phase: InvestigationPhase = InvestigationPhase.COMPLETE
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION
