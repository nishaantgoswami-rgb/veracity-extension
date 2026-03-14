"""Data models for the investigation engine.

This module contains custom Cognee DataPoint subclasses that model the
Veracity investigation domain. These types are the schema for all knowledge
stored in Cognee, expressing the evidence lifecycle, provenance chains,
and structural reasoning patterns from ADR-0008.
"""

from .claim import Claim, EvidenceLink
from .enums import ClaimStatus, EvidenceLifecycle, SourceType, TheoryStatus
from .investigation import (
    Contradiction,
    InvestigationState,
    QueryType,
    StabilityState,
    WorkingModel,
)
from .narrative import NarrativeFrame
from .request import InvestigationDepth, InvestigationRequest
from .results import ClaimResult, InvestigationPhase, InvestigationResult, SourceResult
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
    # Narrative
    "NarrativeFrame",
    # Request
    "InvestigationDepth",
    "InvestigationRequest",
    # Results
    "ClaimResult",
    "InvestigationPhase",
    "InvestigationResult",
    "SourceResult",
    # Theory
    "WorkingTheory",
    "TheoryEvidenceLink",
    # Timeline
    "TimelineEvent",
    # Investigation State
    "Contradiction",
    "InvestigationState",
    "QueryType",
    "StabilityState",
    "WorkingModel",
]
