"""Data models for the investigation engine.

This module contains custom Cognee DataPoint subclasses that model the
Veracity investigation domain. These types are the schema for all knowledge
stored in Cognee, expressing the evidence lifecycle, provenance chains,
and structural reasoning patterns from ADR-0008.
"""

from .claim import Claim, EvidenceLink
from .enums import ClaimStatus, EvidenceLifecycle, SourceType, TheoryStatus
from .inquiry import InquiryEvaluation, InquiryRecommendation, InquiryStatus, LineOfInquiry
from .investigation import (
    Contradiction,
    InvestigationPhase,
    InvestigationState,
    QueryType,
    StabilityState,
    WorkingModel,
)
from .narrative import NarrativeFrame
from .source import Source
from .theory import TheoryEvidenceLink, WorkingTheory
from .timeline import TimelineEvent

__all__ = [
    # Enums
    "ClaimStatus",
    "SourceType",
    "TheoryStatus",
    "EvidenceLifecycle",
    # Claim
    "Claim",
    "EvidenceLink",
    # Source
    "Source",
    # Inquiry
    "InquiryStatus",
    "InquiryRecommendation",
    "InquiryEvaluation",
    "LineOfInquiry",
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
]
