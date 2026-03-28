# Claim Verifier Agent: Cross-Reference Claims, Tag Verification Status

## Bead: Veracity-b7s.1

## Goal
Build the Claim Verifier agent that cross-references extracted claims across all sources in the Cognee knowledge graph. Tags each claim as Verified/Disputed/Unverified/Opinion based on corroboration structure. Builds evidence chains linking claims to supporting and contradicting sources. Updates Claim DataPoints.

## Files to Create
- `engine/src/agents/claim_verifier.py` — the Claim Verifier agent

## Files to Modify
- `engine/src/agents/__init__.py` — export ClaimVerifier

## Requirements

### 1. Claim Verifier Agent (`engine/src/agents/claim_verifier.py`)

```python
"""Claim Verifier: cross-references claims, determines verification status."""
import json

import litellm

from pydantic import BaseModel, Field

from ..config import settings
from ..knowledge.engine import search_knowledge
from ..models import ClaimStatus


class EvidenceChainLink(BaseModel):
    """A link in an evidence chain: a source that supports or contradicts a claim."""
    source_url: str
    source_title: str
    excerpt: str  # relevant excerpt from the source
    relationship: str  # "supports", "contradicts", "qualifies"
    confidence: float = Field(ge=0.0, le=1.0, default=0.5)


class VerifiedClaim(BaseModel):
    """A claim with verification status and evidence chain."""
    text: str
    status: ClaimStatus
    confidence: float = Field(ge=0.0, le=1.0, default=0.5)
    evidence_chain: list[EvidenceChainLink] = Field(default_factory=list)
    reasoning: str = ""  # why this status was assigned


class ClaimVerifierOutput(BaseModel):
    """Output of the Claim Verifier."""
    verified_claims: list[VerifiedClaim]
    total_claims: int
    verified_count: int
    disputed_count: int
    unverified_count: int
    opinion_count: int


class ClaimVerifier:
    """Agent that cross-references claims and determines verification status.

    Verification rules (structural, NOT truth judgments):
    - VERIFIED: Claim appears in 3+ independent sources with consistent details
    - DISPUTED: Sources explicitly contradict each other on this claim
    - UNVERIFIED: Claim appears in <3 sources and no contradictions found
    - OPINION: Claim is inherently subjective (value judgment, prediction, etc.)
    """

    def __init__(self):
        self.model = settings.llm_model

    async def verify_claims(
        self,
        claims: list[dict],
        sources: list[dict],
        dataset_name: str = "default",
    ) -> ClaimVerifierOutput:
        """Cross-reference claims against sources and knowledge graph.

        Args:
            claims: List of extracted claim dicts (from ContentExtractor)
            sources: List of source dicts with url, title, text
            dataset_name: Cognee dataset to search
        """
        verified_claims: list[VerifiedClaim] = []

        for claim_data in claims:
            claim_text = claim_data.get("text", "")
            is_opinion = claim_data.get("is_opinion", False)

            if is_opinion:
                verified_claims.append(VerifiedClaim(
                    text=claim_text,
                    status=ClaimStatus.OPINION,
                    confidence=0.8,
                    reasoning="Identified as opinion/editorial judgment during extraction",
                ))
                continue

            # Search knowledge graph for related information
            kg_results = await search_knowledge(claim_text, dataset_name=dataset_name)

            # Use LLM to cross-reference claim against sources and KG results
            verification = await self._cross_reference(
                claim_text, sources, kg_results
            )
            verified_claims.append(verification)

        counts = {s: 0 for s in ClaimStatus}
        for vc in verified_claims:
            counts[vc.status] += 1

        return ClaimVerifierOutput(
            verified_claims=verified_claims,
            total_claims=len(verified_claims),
            verified_count=counts[ClaimStatus.VERIFIED],
            disputed_count=counts[ClaimStatus.DISPUTED],
            unverified_count=counts[ClaimStatus.UNVERIFIED],
            opinion_count=counts[ClaimStatus.OPINION],
        )

    async def _cross_reference(
        self,
        claim_text: str,
        sources: list[dict],
        kg_results: list,
    ) -> VerifiedClaim:
        """Use LLM to cross-reference a claim against available evidence.

        The LLM determines:
        1. Which sources support, contradict, or qualify the claim
        2. The verification status based on corroboration structure
        3. Confidence level
        """
        # Prepare source summaries for context
        source_summaries = []
        for i, s in enumerate(sources[:15]):  # limit to 15 sources for context
            text_preview = s.get("text", "")[:500]
            source_summaries.append(
                f"[Source {i+1}] {s.get('title', 'Unknown')}\n"
                f"URL: {s.get('url', '')}\n"
                f"Text: {text_preview}"
            )

        # Prepare KG context
        kg_context = ""
        if kg_results:
            kg_items = []
            for r in kg_results[:10]:
                if hasattr(r, "model_dump"):
                    kg_items.append(json.dumps(r.model_dump(), default=str)[:300])
                else:
                    kg_items.append(str(r)[:300])
            kg_context = "\n".join(kg_items)

        prompt = f"""Cross-reference this claim against the provided sources and knowledge graph data.

CLAIM: "{claim_text}"

SOURCES:
{chr(10).join(source_summaries)}

KNOWLEDGE GRAPH DATA:
{kg_context or "(no additional data)"}

Determine:
1. Which sources support this claim (provide excerpts)
2. Which sources contradict this claim (provide excerpts)
3. Which sources qualify/nuance this claim (provide excerpts)

Then assign a verification status:
- "verified": 3+ independent sources corroborate with consistent details
- "disputed": Sources explicitly contradict each other on this claim
- "unverified": Fewer than 3 sources, no contradictions
- "opinion": This is inherently subjective

Return a JSON object:
{{
  "status": "verified|disputed|unverified|opinion",
  "confidence": 0.0-1.0,
  "reasoning": "brief explanation",
  "evidence": [
    {{
      "source_url": "...",
      "source_title": "...",
      "excerpt": "relevant excerpt",
      "relationship": "supports|contradicts|qualifies",
      "confidence": 0.0-1.0
    }}
  ]
}}

Return ONLY the JSON object."""

        try:
            response = await litellm.acompletion(
                model=self.model,
                messages=[
                    {"role": "system", "content": (
                        "You are a claim verification analyst. You determine verification status "
                        "based on corroboration structure, NOT truth. You never judge whether a "
                        "source is trustworthy — you show the shape of evidence."
                    )},
                    {"role": "user", "content": prompt},
                ],
                api_key=settings.llm_api_key,
                temperature=0.1,
            )

            content = response.choices[0].message.content or "{}"
            content = content.strip()
            if content.startswith("```"):
                content = content.split("\n", 1)[1] if "\n" in content else content[3:]
            if content.endswith("```"):
                content = content[:-3]
            content = content.strip()

            data = json.loads(content)

            evidence_chain = [
                EvidenceChainLink(
                    source_url=e.get("source_url", ""),
                    source_title=e.get("source_title", ""),
                    excerpt=e.get("excerpt", ""),
                    relationship=e.get("relationship", "supports"),
                    confidence=e.get("confidence", 0.5),
                )
                for e in data.get("evidence", [])
            ]

            status_str = data.get("status", "unverified")
            try:
                status = ClaimStatus(status_str)
            except ValueError:
                status = ClaimStatus.UNVERIFIED

            return VerifiedClaim(
                text=claim_text,
                status=status,
                confidence=data.get("confidence", 0.5),
                evidence_chain=evidence_chain,
                reasoning=data.get("reasoning", ""),
            )

        except Exception as e:
            return VerifiedClaim(
                text=claim_text,
                status=ClaimStatus.UNVERIFIED,
                confidence=0.0,
                reasoning=f"Verification failed: {e}",
            )
```

## Acceptance Criteria
- [ ] `ClaimVerifier` class with `verify_claims()` method
- [ ] Claims tagged as Verified (3+ corroborating sources), Disputed (contradicting sources), Unverified (insufficient sources), or Opinion (subjective)
- [ ] Evidence chains built with source excerpts and relationship types (supports/contradicts/qualifies)
- [ ] Knowledge graph queried via `search_knowledge()` for cross-referencing
- [ ] LLM used for nuanced cross-reference analysis (not just keyword matching)
- [ ] System prompt enforces no truth judgments (structural analysis only)
- [ ] Output includes counts per status category
- [ ] Graceful error handling: failed verification defaults to UNVERIFIED
- [ ] `ruff check engine/src/agents/claim_verifier.py` passes

## Reference
See `docs/0014-investigation-engine-cognee.md` section 4 (Phase 4) for structural analysis patterns.
See ADR-0008 principles: "No credibility judgments", "Structural reasoning only".
