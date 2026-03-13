"""Types for investigation requests and results."""
from enum import Enum
from pydantic import BaseModel, Field


class InvestigationDepth(str, Enum):
    QUICK_CHECK = "quick_check"
    INVESTIGATION = "investigation"
    DEEP = "deep"


class InvestigationRequest(BaseModel):
    query: str
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION
    user_id: str = ""
    investigation_id: str = ""  # assigned by the API layer


class InvestigationPhase(str, Enum):
    DECOMPOSE = "decompose"
    SEARCH = "search"
    EXTRACT = "extract"
    ANALYZE = "analyze"
    SYNTHESIZE = "synthesize"
    COMPLETE = "complete"


class ClaimResult(BaseModel):
    text: str
    status: str  # verified, disputed, unverified, opinion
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
