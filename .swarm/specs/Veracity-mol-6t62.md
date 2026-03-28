# models/evidence.py — EvidenceStore + EvidenceSnapshot

## Bead: Veracity-mol-6t62

## What to Build

Add `EvidenceStore` class and `EvidenceSnapshot` model to the EXISTING `engine/src/models/evidence.py` (which already has EvidenceItem, Claim, ClaimStatus from a prior step).

## Add to `engine/src/models/evidence.py`

```python
import asyncio  # add to existing imports


class EvidenceSnapshot(BaseModel):
    """Frozen snapshot of evidence store for synthesis."""
    evidence: list[EvidenceItem] = Field(default_factory=list)
    claims: list[Claim] = Field(default_factory=list)
    evidence_count: int = 0
    claim_count: int = 0


class EvidenceStore:
    """Thread-safe in-memory evidence store per investigation.

    Multiple JuniorResearchers write concurrently; Synthesizer reads via snapshot().
    """

    def __init__(self, investigation_id: str):
        self.investigation_id = investigation_id
        self._evidence: dict[str, EvidenceItem] = {}
        self._claims: dict[str, Claim] = {}
        self._lock = asyncio.Lock()

    async def add_evidence(self, item: EvidenceItem) -> str:
        async with self._lock:
            item.investigation_id = self.investigation_id
            self._evidence[item.id] = item
            return item.id

    async def add_claim(self, claim: Claim) -> str:
        async with self._lock:
            self._claims[claim.id] = claim
            return claim.id

    async def link_evidence(
        self, claim_id: str, evidence_id: str, *, supporting: bool = True
    ) -> None:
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

Add to existing imports:
```python
from .evidence import EvidenceSnapshot, EvidenceStore
```
