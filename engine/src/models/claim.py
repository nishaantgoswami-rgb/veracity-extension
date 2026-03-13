from cognee.infrastructure.engine import DataPoint
from pydantic import Field

from .enums import ClaimStatus, EvidenceLifecycle


class EvidenceLink(DataPoint):
    """A link between a claim and a source that provides evidence.

    This DataPoint represents the relationship between a claim and
    a supporting or contradicting source. It captures the excerpt
    from the source and whether it supports or contradicts the claim.
    """

    source_id: str = ""
    excerpt: str = ""
    supports: bool = True  # True = supports claim, False = contradicts
    confidence: float = Field(default=0.5, ge=0.0, le=1.0)

    metadata: dict = {"index_fields": ["excerpt"]}


class Claim(DataPoint):
    """A claim extracted from sources during investigation.

    A claim is an assertion that can be verified, disputed, or remain unverified.
    The system tracks the evidence chain for each claim without making
    credibility judgments - it shows the shape of evidence for the user to evaluate.
    """

    text: str = ""
    status: ClaimStatus = ClaimStatus.UNVERIFIED
    confidence: float = Field(default=0.5, ge=0.0, le=1.0)
    source_refs: list[str] = Field(default_factory=list)
    evidence_chain: list[EvidenceLink] = Field(default_factory=list)
    lifecycle: EvidenceLifecycle = EvidenceLifecycle.ACTIVE
    user_id: str = ""  # multi-tenancy scoping

    metadata: dict = {"index_fields": ["text"]}
