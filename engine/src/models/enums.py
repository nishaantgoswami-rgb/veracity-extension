from enum import StrEnum


class ClaimStatus(StrEnum):
    """Status of a claim in the investigation domain."""

    VERIFIED = "verified"
    DISPUTED = "disputed"
    UNVERIFIED = "unverified"
    OPINION = "opinion"


class SourceType(StrEnum):
    """Type of a source in the investigation domain."""

    GOVERNMENT = "government"
    ACADEMIC = "academic"
    NEWS = "news"
    BLOG = "blog"
    SOCIAL_MEDIA = "social_media"
    PRESS_RELEASE = "press_release"
    LEGAL = "legal"
    DATA_REPOSITORY = "data_repository"
    PRIMARY_DOCUMENT = "primary_document"
    OTHER = "other"


class TheoryStatus(StrEnum):
    """Status of a working theory in the investigation domain."""

    ACTIVE = "active"
    REFINED = "refined"
    ABANDONED = "abandoned"
    DISMISSED = "dismissed"    # user explicitly dismissed
    MERGED = "merged"          # merged into another theory
    SUPERSEDED = "superseded"  # split into child theories


class EdgeRelationship(StrEnum):
    """Relationship type for a provenance edge (child cites parent)."""

    CITES = "cites"
    QUOTES = "quotes"
    REFERENCES = "references"
    REPUBLISHES = "republishes"


class ConvergenceSignificance(StrEnum):
    """Structural significance level of a convergence point in the provenance DAG."""

    HIGH = "high"    # 5+ incoming paths
    MEDIUM = "medium"  # 3-4 incoming paths
    LOW = "low"      # 2 incoming paths


class EvidenceLifecycle(StrEnum):
    """Lifecycle state of evidence in the investigation domain.

    These states represent the lifecycle of information as described in ADR-0008.
    The system tracks these states to show the shape of evidence without making
    credibility judgments.
    """

    ACTIVE = "active"
    SUPERSEDED = "superseded"
    RETRACTED = "retracted"
    NEGATED = "negated"
    FABRICATED = "fabricated"
    RECONTEXTUALIZED = "recontextualized"
