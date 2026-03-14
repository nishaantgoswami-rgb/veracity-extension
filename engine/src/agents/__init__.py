"""Investigation agents."""
from .assistant import AssistantDecision, AssistantResearcher, NextAction
from .base import BaseAgent
from .claim_verifier import (
    ClaimVerifier,
    ClaimVerifierOutput,
    EvidenceChainLink,
    VerifiedClaim,
)
from .content_extractor import (
    ContentExtractor,
    ContentExtractorOutput,
    ExtractionResult,
)
from .junior import JuniorReport, JuniorResearcher
from .narrative_analyst import (
    FrameDetection,
    NarrativeAnalyst,
    NarrativeAnalystOutput,
    OmissionPattern,
)
from .source_hunter import (
    HunterResult,
    SourceClassification,
    SourceHunter,
    SourceHunterOutput,
)
from .timeline_builder import (
    PublicationCluster,
    TimelineBuilder,
    TimelineBuilderOutput,
    TimelineConflict,
    TimelineEventResult,
)

__all__ = [
    "BaseAgent",
    "AssistantResearcher",
    "AssistantDecision",
    "NextAction",
    "JuniorResearcher",
    "JuniorReport",
    "SourceHunter",
    "SourceHunterOutput",
    "HunterResult",
    "SourceClassification",
    "ContentExtractor",
    "ContentExtractorOutput",
    "ExtractionResult",
    "ClaimVerifier",
    "ClaimVerifierOutput",
    "EvidenceChainLink",
    "VerifiedClaim",
    "NarrativeAnalyst",
    "NarrativeAnalystOutput",
    "FrameDetection",
    "OmissionPattern",
    "TimelineBuilder",
    "TimelineBuilderOutput",
    "TimelineEventResult",
    "TimelineConflict",
    "PublicationCluster",
]
