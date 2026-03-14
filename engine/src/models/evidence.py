"""Evidence models for the investigation engine.

This module contains evidence tracking models for the investigation engine.
EvidenceItem represents individual pieces of evidence, EvidenceSnapshot
is a frozen view for synthesis, and EvidenceStore is a thread-safe
in-memory store for concurrent access by JuniorResearchers.
"""

import asyncio
from uuid import uuid4

from pydantic import BaseModel, Field

from .claim import Claim, EvidenceLink
from .enums import EvidenceLifecycle


class EvidenceItem(BaseModel):
    """A piece of evidence in the investigation.

    EvidenceItems are individual units of evidence gathered during investigation.
    They can be text excerpts, URLs, images, or other supporting materials.
    The system tracks provenance and lifecycle state without making
    credibility judgments.
    """

    id: str = Field(default_factory=lambda: str(uuid4()))
    investigation_id: str = ""
    content: str = ""
    source_url: str | None = None
    source_title: str | None = None
    excerpt: str | None = None
    lifecycle: EvidenceLifecycle = EvidenceLifecycle.ACTIVE
    # Tags for categorization and search
    tags: list[str] = Field(default_factory=list)
    # Extracted entities from this evidence
    entities: list[str] = Field(default_factory=list)
    # Confidence in the evidence's authenticity/reliability (0-1)
    confidence: float = Field(default=0.5, ge=0.0, le=1.0)
    user_id: str = ""  # multi-tenancy scoping


class EvidenceSnapshot(BaseModel):
    """Frozen snapshot of evidence store for synthesis.

    A point-in-time view of the evidence store used by the Synthesizer
    to generate theories and summaries. This is a read-only snapshot
    that captures the state at a specific moment.
    """

    evidence: list[EvidenceItem] = Field(default_factory=list)
    claims: list[Claim] = Field(default_factory=list)
    evidence_count: int = 0
    claim_count: int = 0


class EvidenceStore:
    """Thread-safe in-memory evidence store per investigation.

    Multiple JuniorResearchers write concurrently to this store while
    the Synthesizer reads via snapshot(). Uses asyncio.Lock for
    thread-safe concurrent access.

    The store maintains evidence items and claims with support for
    linking evidence to claims (supporting or contradicting).
    """

    def __init__(self, investigation_id: str):
        self.investigation_id = investigation_id
        self._evidence: dict[str, EvidenceItem] = {}
        self._claims: dict[str, Claim] = {}
        self._lock = asyncio.Lock()

    async def add_evidence(self, item: EvidenceItem) -> str:
        """Add an evidence item to the store.

        Args:
            item: The EvidenceItem to add.

        Returns:
            The ID of the added evidence item.
        """
        async with self._lock:
            item.investigation_id = self.investigation_id
            self._evidence[item.id] = item
            return item.id

    async def add_claim(self, claim: Claim) -> str:
        """Add a claim to the store.

        Args:
            claim: The Claim to add.

        Returns:
            The ID of the added claim.
        """
        async with self._lock:
            self._claims[claim.id] = claim
            return claim.id

    async def link_evidence(
        self, claim_id: str, evidence_id: str, *, supporting: bool = True
    ) -> None:
        """Link evidence to a claim as supporting or contradicting.

        Args:
            claim_id: The ID of the claim to link to.
            evidence_id: The ID of the evidence to link.
            supporting: If True, link as supporting evidence.
                       If False, link as contradicting evidence.
        """
        async with self._lock:
            claim = self._claims.get(claim_id)
            if not claim:
                return
            # Dedup guard: prevent duplicate links from concurrent juniors
            if any(
                lnk.source_id == evidence_id and lnk.supports == supporting
                for lnk in claim.evidence_chain
            ):
                return
            link = EvidenceLink(
                source_id=evidence_id,
                supports=supporting,
                confidence=0.5,
            )
            claim.evidence_chain.append(link)

    async def get_evidence(self, evidence_id: str) -> EvidenceItem | None:
        """Get an evidence item by ID.

        Args:
            evidence_id: The ID of the evidence to retrieve.

        Returns:
            The EvidenceItem if found, None otherwise.
        """
        async with self._lock:
            return self._evidence.get(evidence_id)

    async def get_claim(self, claim_id: str) -> Claim | None:
        """Get a claim by ID.

        Args:
            claim_id: The ID of the claim to retrieve.

        Returns:
            The Claim if found, None otherwise.
        """
        async with self._lock:
            return self._claims.get(claim_id)

    async def snapshot(self) -> EvidenceSnapshot:
        """Create a frozen snapshot of the current evidence store.

        This method is used by the Synthesizer to get a consistent
        point-in-time view of all evidence and claims for synthesis.

        Returns:
            An EvidenceSnapshot containing all evidence and claims.
        """
        async with self._lock:
            evidence = list(self._evidence.values())
            claims = list(self._claims.values())
            return EvidenceSnapshot(
                evidence=evidence,
                claims=claims,
                evidence_count=len(evidence),
                claim_count=len(claims),
            )
