from cognee.infrastructure.engine import DataPoint
from pydantic import Field

from .enums import TheoryStatus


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

    metadata: dict = {"index_fields": ["statement"]}
