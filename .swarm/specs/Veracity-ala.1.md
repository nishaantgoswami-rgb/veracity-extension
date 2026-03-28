# models/evidence.py — EvidenceItem, Claim, EvidenceStore

## Bead: Veracity-ala.1

## What to Build

Create `engine/src/models/evidence.py` with three Pydantic models and one store class.

**IMPORTANT**: The existing `engine/src/models/` directory has Cognee DataPoint models (claim.py, source.py, etc.). These are for the knowledge graph. Your new models are for the investigation engine's internal evidence tracking — they are SEPARATE and do NOT extend DataPoint.

## File: `engine/src/models/evidence.py`

```python
"""Evidence storage for investigation engine v2."""
import asyncio
import uuid
from datetime import datetime, timezone
from enum import StrEnum

from pydantic import BaseModel, Field


class ClaimStatus(StrEnum):
    VERIFIED = "verified"
    DISPUTED = "disputed"
    UNVERIFIED = "unverified"
    OPINION = "opinion"


class EvidenceItem(BaseModel):
    """A single piece of evidence discovered during investigation."""
    id: str = Field(default_factory=lambda: str(uuid.uuid4()))
    investigation_id: str = ""
    line_of_inquiry_id: str = ""
    source_url: str = ""
    source_title: str = ""
    excerpt: str = ""          # key excerpt from source
    full_text: str = ""        # full scraped text (optional)
    source_type: str = ""      # news, academic, social_media, government, etc.
    author: str | None = None
    published_date: str | None = None
    discovered_at: datetime = Field(default_factory=lambda: datetime.now(timezone.utc))
    discovered_by: str = ""    # agent_id that found this
    relevance: float = 0.5    # 0-1 relevance to LOI
    credibility_signals: dict = Field(default_factory=dict)


class Claim(BaseModel):
    """A claim extracted from evidence."""
    id: str = Field(default_factory=lambda: str(uuid.uuid4()))
    text: str
    source_evidence_ids: list[str] = Field(default_factory=list)
    status: ClaimStatus = ClaimStatus.UNVERIFIED
    confidence: float = 0.5
    supporting_evidence_ids: list[str] = Field(default_factory=list)
    contradicting_evidence_ids: list[str] = Field(default_factory=list)


class EvidenceSnapshot(BaseModel):
    """Frozen snapshot of evidence store for synthesis — immutable."""
    evidence: list[EvidenceItem] = Field(default_factory=list)
    claims: list[Claim] = Field(default_factory=list)
    evidence_count: int = 0
    claim_count: int = 0


class EvidenceStore:
    """Thread-safe in-memory evidence store per investigation.

    Multiple JuniorResearchers write concurrently; Synthesizer reads
    via snapshot().
    """

    def __init__(self, investigation_id: str):
        self.investigation_id = investigation_id
        self._evidence: dict[str, EvidenceItem] = {}
        self._claims: dict[str, Claim] = {}
        self._lock = asyncio.Lock()

    async def add_evidence(self, item: EvidenceItem) -> str:
        """Add evidence item, return its ID."""
        async with self._lock:
            item.investigation_id = self.investigation_id
            self._evidence[item.id] = item
            return item.id

    async def add_claim(self, claim: Claim) -> str:
        """Add claim, return its ID."""
        async with self._lock:
            self._claims[claim.id] = claim
            return claim.id

    async def link_evidence(
        self, claim_id: str, evidence_id: str, *, supporting: bool = True
    ) -> None:
        """Link evidence to a claim as supporting or contradicting."""
        async with self._lock:
            claim = self._claims.get(claim_id)
            if not claim:
                return
            if supporting:
                if evidence_id not in claim.supporting_evidence_ids:
                    claim.supporting_evidence_ids.append(evidence_id)
            else:
                if evidence_id not in claim.contradicting_evidence_ids:
                    claim.contradicting_evidence_ids.append(evidence_id)

    async def get_evidence(self, evidence_id: str) -> EvidenceItem | None:
        async with self._lock:
            return self._evidence.get(evidence_id)

    async def get_claim(self, claim_id: str) -> Claim | None:
        async with self._lock:
            return self._claims.get(claim_id)

    async def snapshot(self) -> EvidenceSnapshot:
        """Return a frozen snapshot for synthesis. Safe to read without lock."""
        async with self._lock:
            evidence = list(self._evidence.values())
            claims = list(self._claims.values())
            return EvidenceSnapshot(
                evidence=evidence,
                claims=claims,
                evidence_count=len(evidence),
                claim_count=len(claims),
            )
```

## Update `engine/src/models/__init__.py`

Add imports for the new evidence types so they're accessible:
```python
from .evidence import Claim, ClaimStatus, EvidenceItem, EvidenceSnapshot, EvidenceStore
```

## Testing

The EvidenceStore should work correctly with concurrent writes:
```python
async def test_concurrent_writes():
    store = EvidenceStore("test-inv")
    tasks = [store.add_evidence(EvidenceItem(source_url=f"http://example.com/{i}")) for i in range(10)]
    ids = await asyncio.gather(*tasks)
    snapshot = await store.snapshot()
    assert snapshot.evidence_count == 10
```
