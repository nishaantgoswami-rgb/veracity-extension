"""Data models for the investigation engine.

This module contains custom Cognee DataPoint subclasses that model the
Veracity investigation domain. These types are the schema for all knowledge
stored in Cognee, expressing the evidence lifecycle, provenance chains,
and structural reasoning patterns from ADR-0008.

The module also contains plain Pydantic models (in evidence.py) for use
outside of Cognee storage, such as API request/response handling.
"""

from .claim import Claim as CognifyClaim
from .claim import EvidenceLink
from .enums import ClaimStatus as CognifyClaimStatus
from .enums import EvidenceLifecycle, SourceType, TheoryStatus
from .evidence import Claim, ClaimStatus, EvidenceItem, EvidenceSnapshot, EvidenceStore
from .inquiry import (
    InquiryEvaluation,
    InquiryRecommendation,
    InquiryStatus,
    LineOfInquiry,
)
from .investigation import (
    Contradiction,
    InvestigationPhase,
    InvestigationState,
    QueryType,
    StabilityState,
    WorkingModel,
)
from .narrative import NarrativeFrame
from .request import InvestigationDepth, InvestigationRequest
from .results import ClaimResult, InvestigationResult, SourceResult
from .source import Source
from .theory import TheoryEvidenceLink, WorkingTheory
from .timeline import TimelineEvent

__all__ = [
    # Evidence.py models (plain Pydantic BaseModel)
    "ClaimStatus",
    "Claim",
    "EvidenceItem",
    "EvidenceSnapshot",
    "EvidenceStore",
    # Cognee DataPoint models
    "CognifyClaimStatus",
    "CognifyClaim",
    # Enums
    "SourceType",
    "TheoryStatus",
    "EvidenceLifecycle",
    # Claim
    "EvidenceLink",
    # Inquiry
    "InquiryEvaluation",
    "InquiryRecommendation",
    "InquiryStatus",
    "LineOfInquiry",
    # Source
    "Source",
    # Narrative
    "NarrativeFrame",
    # Theory
    "WorkingTheory",
    "TheoryEvidenceLink",
    # Timeline
    "TimelineEvent",
    # Investigation State
    "Contradiction",
    "InvestigationPhase",
    "InvestigationState",
    "QueryType",
    "StabilityState",
    "WorkingModel",
    # Request
    "InvestigationDepth",
    "InvestigationRequest",
    # Results
    "ClaimResult",
    "InvestigationResult",
    "SourceResult",
]
