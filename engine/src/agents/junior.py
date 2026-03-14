"""Junior researcher models for investigation engine v2."""
from pydantic import BaseModel, Field


class JuniorReport(BaseModel):
    """Report from a junior researcher on a single line of inquiry.

    This is the output from a JuniorResearcher's investigation of a LOI.
    It contains the findings, evidence gathered, and claims extracted.
    """

    loi_id: str = ""  # The Line of Inquiry this report addresses
    loi_question: str = ""  # The question being investigated
    findings: list[str] = Field(default_factory=list)  # Key findings
    evidence_gathered: list[str] = Field(default_factory=list)  # Evidence IDs
    claims_extracted: list[str] = Field(default_factory=list)  # Claim IDs
    summary: str = ""  # Brief summary of what was found
    confidence: float = 0.0  # Confidence in findings (0.0-1.0)
    gaps_identified: list[str] = Field(default_factory=list)  # Gaps in the research
    tool_calls_used: int = 0
