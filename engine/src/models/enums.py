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
