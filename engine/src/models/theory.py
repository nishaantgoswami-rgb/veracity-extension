from cognee.infrastructure.engine import DataPoint
from pydantic import BaseModel, Field

from .enums import TheoryStatus


class EvidenceBalance(BaseModel):
    """Pre-computed evidence distribution for a theory.

    These are evidence distribution metrics, NOT probability scores.
    balance_ratio of 0.78 means '78% of linked evidence supports this theory',
    NOT '78% chance of being true'.
    """

    supporting_count: int = 0
    contradicting_count: int = 0
    qualifying_count: int = 0
    total_strength: float = 0.0    # sum of supporting strengths
    contra_strength: float = 0.0   # sum of contradicting strengths
    net_support: float = 0.0       # total_strength - contra_strength
    balance_ratio: float = 0.5     # normalized 0-1


class TheoryEvidenceLink(DataPoint):
    """A link between a working theory and supporting/contradicting evidence.

    This DataPoint represents the relationship between a theory and the
    claims that support, contradict, or qualify it.
    """

    claim_id: str = ""
    relationship: str = "supports"  # "supports", "contradicts", "qualifies"
    strength: float = Field(default=1.0, ge=0.0, le=1.0)

    metadata: dict = {"index_fields": []}


class WorkingTheory(DataPoint):
    """A working theory in the investigation domain.

    Working theories represent hypotheses about what the evidence shows.
    Multiple theories can exist with equal standing - the system never
    collapses them prematurely. The user decides which theory best fits
    the evidence.

    The reasoning_chain field documents how the theory was derived from
    the evidence, supporting the principle of transparent reasoning.
    """

    statement: str = ""
    reasoning_chain: str = ""  # how the theory was derived
    evidence_links: list[TheoryEvidenceLink] = Field(default_factory=list)
    status: TheoryStatus = TheoryStatus.ACTIVE
    user_id: str = ""
    created_by: str = "system"           # "system" or "user"
    summary: str = ""                    # one-line plain-language summary
    last_updated: str = ""               # ISO timestamp
    parent_theory_id: str | None = None  # if split from another theory
    merged_into_id: str | None = None    # if merged into another theory
    evidence_balance: EvidenceBalance = Field(default_factory=EvidenceBalance)

    metadata: dict = {"index_fields": ["statement"]}
