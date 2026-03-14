"""Evidence models for investigation engine v2."""
import uuid
from datetime import datetime
from enum import StrEnum

from pydantic import BaseModel, Field


class ClaimStatus(StrEnum):
    VERIFIED = "verified"
    DISPUTED = "disputed"
    UNVERIFIED = "unverified"
    OPINION = "opinion"


class EvidenceItem(BaseModel):
    """A single piece of evidence discovered during investigation."""
    id: str = Field(default_factory=lambda: str(uuid.uuid4()))
    investigation_id: str = ""
    line_of_inquiry_id: str = ""
    source_url: str = ""
    source_title: str = ""
    excerpt: str = ""
    full_text: str = ""
    source_type: str = ""
    author: str | None = None
    published_date: str | None = None
    discovered_at: datetime = Field(default_factory=lambda: datetime.now(datetime.UTC))
    discovered_by: str = ""
    relevance: float = 0.5
    credibility_signals: dict = Field(default_factory=dict)


class Claim(BaseModel):
    """A claim extracted from evidence."""
    id: str = Field(default_factory=lambda: str(uuid.uuid4()))
    text: str
    source_evidence_ids: list[str] = Field(default_factory=list)
    status: ClaimStatus = ClaimStatus.UNVERIFIED
    confidence: float = 0.5
    supporting_evidence_ids: list[str] = Field(default_factory=list)
    contradicting_evidence_ids: list[str] = Field(default_factory=list)
