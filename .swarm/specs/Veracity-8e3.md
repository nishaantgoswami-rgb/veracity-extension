# Implement Cognee Domain Model (Veracity DataPoints)

## Bead: Veracity-8e3

## Goal
Define custom Cognee DataPoint subclasses that model the Veracity investigation domain. These types are the schema for all knowledge stored in Cognee. They must express the evidence lifecycle, provenance chains, and structural reasoning patterns from ADR-0008.

## Files to Create
- `engine/src/models/__init__.py` — re-export all DataPoint types
- `engine/src/models/claim.py` — Claim DataPoint
- `engine/src/models/source.py` — Source DataPoint
- `engine/src/models/narrative.py` — NarrativeFrame DataPoint
- `engine/src/models/theory.py` — WorkingTheory DataPoint
- `engine/src/models/timeline.py` — TimelineEvent DataPoint
- `engine/src/models/enums.py` — shared enums (ClaimStatus, SourceType, TheoryStatus, EvidenceLifecycle)

## Requirements

### 1. Shared Enums (`engine/src/models/enums.py`)

```python
from enum import Enum

class ClaimStatus(str, Enum):
    VERIFIED = "verified"
    DISPUTED = "disputed"
    UNVERIFIED = "unverified"
    OPINION = "opinion"

class SourceType(str, Enum):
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

class TheoryStatus(str, Enum):
    ACTIVE = "active"
    REFINED = "refined"
    ABANDONED = "abandoned"

class EvidenceLifecycle(str, Enum):
    ACTIVE = "active"
    SUPERSEDED = "superseded"
    RETRACTED = "retracted"
    NEGATED = "negated"
    FABRICATED = "fabricated"
    RECONTEXTUALIZED = "recontextualized"
```

### 2. Claim DataPoint (`engine/src/models/claim.py`)

```python
from cognee.infrastructure.engine import DataPoint
from pydantic import Field
from .enums import ClaimStatus, EvidenceLifecycle

class EvidenceLink(DataPoint):
    source_id: str
    excerpt: str
    supports: bool  # True = supports claim, False = contradicts
    confidence: float = Field(ge=0.0, le=1.0)

    metadata: dict = {"index_fields": ["excerpt"]}

class Claim(DataPoint):
    text: str
    status: ClaimStatus = ClaimStatus.UNVERIFIED
    confidence: float = Field(default=0.5, ge=0.0, le=1.0)
    source_refs: list[str] = Field(default_factory=list)
    evidence_chain: list[EvidenceLink] = Field(default_factory=list)
    lifecycle: EvidenceLifecycle = EvidenceLifecycle.ACTIVE
    user_id: str = ""  # multi-tenancy scoping

    metadata: dict = {"index_fields": ["text"]}
```

### 3. Source DataPoint (`engine/src/models/source.py`)

```python
from cognee.infrastructure.engine import DataPoint
from pydantic import Field
from .enums import SourceType

class Source(DataPoint):
    url: str
    title: str
    full_text: str = ""
    source_type: SourceType = SourceType.OTHER
    credibility_indicators: dict = Field(default_factory=dict)
    # Structural indicators, NOT judgments:
    # - has_byline: bool
    # - has_date: bool
    # - domain_type: str (from URL patterns)
    # - citation_count: int (how many other sources cite this)
    # - is_primary: bool
    published_date: str | None = None
    author: str | None = None
    user_id: str = ""

    metadata: dict = {"index_fields": ["title", "full_text"]}
```

### 4. NarrativeFrame DataPoint (`engine/src/models/narrative.py`)

```python
from cognee.infrastructure.engine import DataPoint
from pydantic import Field

class NarrativeFrame(DataPoint):
    label: str  # e.g., "Conservative framing", "Economic focus"
    emphasis: list[str] = Field(default_factory=list)  # what this frame highlights
    omissions: list[str] = Field(default_factory=list)  # what this frame leaves out
    source_refs: list[str] = Field(default_factory=list)
    user_id: str = ""

    metadata: dict = {"index_fields": ["label"]}
```

### 5. WorkingTheory DataPoint (`engine/src/models/theory.py`)

```python
from cognee.infrastructure.engine import DataPoint
from pydantic import Field
from .enums import TheoryStatus

class TheoryEvidenceLink(DataPoint):
    claim_id: str
    relationship: str  # "supports", "contradicts", "qualifies"
    strength: float = Field(ge=0.0, le=1.0)

    metadata: dict = {"index_fields": []}

class WorkingTheory(DataPoint):
    statement: str
    reasoning_chain: str = ""  # how the theory was derived
    evidence_links: list[TheoryEvidenceLink] = Field(default_factory=list)
    status: TheoryStatus = TheoryStatus.ACTIVE
    user_id: str = ""

    metadata: dict = {"index_fields": ["statement"]}
```

### 6. TimelineEvent DataPoint (`engine/src/models/timeline.py`)

```python
from cognee.infrastructure.engine import DataPoint
from pydantic import Field

class TimelineEvent(DataPoint):
    date: str  # ISO 8601 date or date range
    description: str
    source_refs: list[str] = Field(default_factory=list)
    confidence: float = Field(default=0.5, ge=0.0, le=1.0)
    conflicting_dates: list[str] = Field(default_factory=list)  # alternative dates from other sources
    user_id: str = ""

    metadata: dict = {"index_fields": ["description"]}
```

### 7. Package Init (`engine/src/models/__init__.py`)

```python
from .enums import ClaimStatus, SourceType, TheoryStatus, EvidenceLifecycle
from .claim import Claim, EvidenceLink
from .source import Source
from .narrative import NarrativeFrame
from .theory import WorkingTheory, TheoryEvidenceLink
from .timeline import TimelineEvent

__all__ = [
    "ClaimStatus", "SourceType", "TheoryStatus", "EvidenceLifecycle",
    "Claim", "EvidenceLink",
    "Source",
    "NarrativeFrame",
    "WorkingTheory", "TheoryEvidenceLink",
    "TimelineEvent",
]
```

## Acceptance Criteria
- [ ] All 6 DataPoint classes defined with correct field types and defaults
- [ ] All enums defined with string values
- [ ] `metadata.index_fields` set on every DataPoint for semantic search
- [ ] `user_id` field on every top-level DataPoint for multi-tenancy
- [ ] EvidenceLifecycle enum covers all lifecycle states from ADR-0008
- [ ] All models importable from `engine.src.models`
- [ ] Models pass Pydantic validation (construct a test instance of each)

## Reference
See `docs/0014-investigation-engine-cognee.md` section 3 for the DataPoint definitions.
See ADR-0008 (referenced in ADR-0014) for evidence lifecycle states and inference patterns.
