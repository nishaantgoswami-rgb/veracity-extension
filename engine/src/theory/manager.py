"""TheoryManager — evidence balance computation and theory lifecycle management."""

import logging
from datetime import datetime, timezone
from uuid import uuid4

from pydantic import BaseModel

from ..models.claim import Claim
from ..models.enums import TheoryStatus
from ..models.theory import EvidenceBalance, TheoryEvidenceLink, WorkingTheory

logger = logging.getLogger(__name__)


def _now_iso() -> str:
    """Return current UTC time as ISO 8601 string."""
    return datetime.now(timezone.utc).isoformat()


class ConflictingEvidence(BaseModel):
    """A claim that has different relationships to two theories."""

    claim_id: str
    relationship_to_a: str    # "supports" / "contradicts" / "qualifies"
    relationship_to_b: str
    strength_for_a: float
    strength_for_b: float


class TheoryComparison(BaseModel):
    """Side-by-side comparison of two theories."""

    theory_a_id: str
    theory_b_id: str
    theory_a_statement: str
    theory_b_statement: str
    shared_evidence: list[str]             # claim_ids in both
    unique_to_a: list[str]                 # claim_ids only in A
    unique_to_b: list[str]                 # claim_ids only in B
    conflicting: list[ConflictingEvidence]  # same claim, different relationship
    verdict_hint: str                      # structural observation, NOT truth judgment


class TheoryManager:
    """Manages working theories for an investigation.

    Handles evidence balance computation, theory lifecycle (create, dismiss,
    merge, split), and comparison between theories. Never makes credibility
    judgments — all operations are structural.
    """

    def __init__(self, investigation_id: str):
        self.investigation_id = investigation_id

    # ------------------------------------------------------------------
    # Balance computation
    # ------------------------------------------------------------------

    def compute_balance(self, theory: WorkingTheory) -> EvidenceBalance:
        """Compute evidence balance from theory's evidence_links.

        Counts links by relationship type, sums strengths, and computes
        balance_ratio as supporting / (supporting + contradicting).
        Qualifying evidence does not count toward the ratio denominator.
        If no supporting or contradicting links exist, ratio defaults to 0.5.

        Args:
            theory: The WorkingTheory whose evidence_links to evaluate.

        Returns:
            A fresh EvidenceBalance reflecting the current link state.
        """
        supporting_count = 0
        contradicting_count = 0
        qualifying_count = 0
        total_strength = 0.0
        contra_strength = 0.0

        for link in theory.evidence_links:
            rel = link.relationship.lower()
            if rel == "supports":
                supporting_count += 1
                total_strength += link.strength
            elif rel == "contradicts":
                contradicting_count += 1
                contra_strength += link.strength
            elif rel == "qualifies":
                qualifying_count += 1

        net_support = total_strength - contra_strength

        denominator = supporting_count + contradicting_count
        if denominator > 0:
            balance_ratio = supporting_count / denominator
        else:
            balance_ratio = 0.5

        return EvidenceBalance(
            supporting_count=supporting_count,
            contradicting_count=contradicting_count,
            qualifying_count=qualifying_count,
            total_strength=total_strength,
            contra_strength=contra_strength,
            net_support=net_support,
            balance_ratio=balance_ratio,
        )

    def recompute_all_balances(
        self, theories: list[WorkingTheory]
    ) -> list[WorkingTheory]:
        """Recompute evidence balance for all active theories.

        Non-active theories are returned unchanged. Returns a new list
        with updated WorkingTheory copies for active entries.

        Args:
            theories: The full list of working theories to update.

        Returns:
            Updated list of WorkingTheory instances.
        """
        updated: list[WorkingTheory] = []
        for theory in theories:
            if theory.status == TheoryStatus.ACTIVE:
                balance = self.compute_balance(theory)
                updated.append(
                    theory.model_copy(
                        update={"evidence_balance": balance, "last_updated": _now_iso()}
                    )
                )
            else:
                updated.append(theory)
        return updated

    # ------------------------------------------------------------------
    # Theory lifecycle
    # ------------------------------------------------------------------

    def create_user_theory(
        self,
        statement: str,
        summary: str,
        user_id: str,
        existing_claims: list[Claim] | None = None,
    ) -> WorkingTheory:
        """Create a new user-authored theory.

        If existing_claims is provided, auto-links them using simple
        keyword matching against the theory statement. No LLM is involved
        — this keeps creation fast and deterministic.

        Args:
            statement: The full theory statement.
            summary: One-line plain-language summary for display.
            user_id: The user creating the theory.
            existing_claims: Optional list of claims to auto-link.

        Returns:
            A new WorkingTheory with ACTIVE status and created_by="user".
        """
        now = _now_iso()
        theory_id = str(uuid4())

        evidence_links: list[TheoryEvidenceLink] = []
        if existing_claims:
            statement_lower = statement.lower()
            keywords = [
                word
                for word in statement_lower.split()
                if len(word) > 4  # skip short stop-words
            ]
            for claim in existing_claims:
                claim_text_lower = claim.text.lower()
                if any(kw in claim_text_lower for kw in keywords):
                    link = TheoryEvidenceLink(
                        id=str(uuid4()),
                        claim_id=claim.id,
                        relationship="supports",
                        strength=1.0,
                    )
                    evidence_links.append(link)

        theory = WorkingTheory(
            id=theory_id,
            statement=statement,
            summary=summary,
            user_id=user_id,
            created_by="user",
            status=TheoryStatus.ACTIVE,
            reasoning_chain="",
            evidence_links=evidence_links,
            last_updated=now,
        )

        # Compute initial balance from auto-linked evidence
        theory = theory.model_copy(update={"evidence_balance": self.compute_balance(theory)})

        logger.debug(
            "Created user theory %s with %d auto-linked claims",
            theory_id,
            len(evidence_links),
        )
        return theory

    def dismiss_theory(self, theory: WorkingTheory) -> WorkingTheory:
        """Mark theory as dismissed.

        Args:
            theory: The theory to dismiss.

        Returns:
            Updated WorkingTheory with DISMISSED status.
        """
        return theory.model_copy(
            update={
                "status": TheoryStatus.DISMISSED,
                "last_updated": _now_iso(),
            }
        )

    def merge_theories(
        self,
        source: WorkingTheory,
        target: WorkingTheory,
    ) -> tuple[WorkingTheory, WorkingTheory]:
        """Merge source into target.

        Source receives MERGED status with merged_into_id set.
        Target gains source's evidence links, deduplicated by claim_id.
        Balance is recomputed on the updated target.

        Args:
            source: The theory to absorb (will become MERGED).
            target: The theory that absorbs source's evidence.

        Returns:
            (updated_source, updated_target) — source has MERGED status,
            target has merged evidence links and recomputed balance.
        """
        now = _now_iso()

        # Dedup by claim_id — target's existing links take precedence
        existing_claim_ids = {lnk.claim_id for lnk in target.evidence_links}
        new_links = list(target.evidence_links)
        for link in source.evidence_links:
            if link.claim_id not in existing_claim_ids:
                new_links.append(link)
                existing_claim_ids.add(link.claim_id)

        updated_target = target.model_copy(
            update={"evidence_links": new_links, "last_updated": now}
        )
        updated_target = updated_target.model_copy(
            update={"evidence_balance": self.compute_balance(updated_target)}
        )

        updated_source = source.model_copy(
            update={
                "status": TheoryStatus.MERGED,
                "merged_into_id": target.id,
                "last_updated": now,
            }
        )

        logger.debug(
            "Merged theory %s into %s (%d links absorbed)",
            source.id,
            target.id,
            len(new_links) - len(target.evidence_links),
        )
        return updated_source, updated_target

    def split_theory(
        self,
        theory: WorkingTheory,
        statement_a: str,
        statement_b: str,
    ) -> tuple[WorkingTheory, WorkingTheory, WorkingTheory]:
        """Split a theory into two child theories.

        The original theory receives SUPERSEDED status. Both children clone
        the original's evidence links and have their balances computed from
        those cloned links. parent_theory_id is set on both children.

        Args:
            theory: The theory to split.
            statement_a: Statement for the first child theory.
            statement_b: Statement for the second child theory.

        Returns:
            (superseded_parent, child_a, child_b) tuple.
        """
        now = _now_iso()

        def _make_child(statement: str) -> WorkingTheory:
            cloned_links = [
                TheoryEvidenceLink(
                    id=str(uuid4()),
                    claim_id=lnk.claim_id,
                    relationship=lnk.relationship,
                    strength=lnk.strength,
                )
                for lnk in theory.evidence_links
            ]
            child = WorkingTheory(
                id=str(uuid4()),
                statement=statement,
                summary="",
                user_id=theory.user_id,
                created_by=theory.created_by,
                status=TheoryStatus.ACTIVE,
                reasoning_chain=theory.reasoning_chain,
                evidence_links=cloned_links,
                parent_theory_id=theory.id,
                last_updated=now,
            )
            return child.model_copy(
                update={"evidence_balance": self.compute_balance(child)}
            )

        superseded = theory.model_copy(
            update={"status": TheoryStatus.SUPERSEDED, "last_updated": now}
        )
        child_a = _make_child(statement_a)
        child_b = _make_child(statement_b)

        logger.debug(
            "Split theory %s into %s and %s",
            theory.id,
            child_a.id,
            child_b.id,
        )
        return superseded, child_a, child_b

    # ------------------------------------------------------------------
    # Evidence link management
    # ------------------------------------------------------------------

    def link_evidence(
        self,
        theory: WorkingTheory,
        claim_id: str,
        relationship: str,
        strength: float = 1.0,
    ) -> WorkingTheory:
        """Manually link a claim to a theory.

        If a link for the same claim_id already exists, it is replaced.
        Balance is recomputed after the update.

        Args:
            theory: The theory to link evidence to.
            claim_id: The ID of the claim to link.
            relationship: One of "supports", "contradicts", "qualifies".
            strength: Link strength in [0.0, 1.0], default 1.0.

        Returns:
            Updated WorkingTheory with new link and recomputed balance.
        """
        # Replace existing link for this claim_id if present
        filtered = [lnk for lnk in theory.evidence_links if lnk.claim_id != claim_id]
        new_link = TheoryEvidenceLink(
            id=str(uuid4()),
            claim_id=claim_id,
            relationship=relationship,
            strength=max(0.0, min(1.0, strength)),
        )
        updated_links = filtered + [new_link]

        updated = theory.model_copy(
            update={"evidence_links": updated_links, "last_updated": _now_iso()}
        )
        return updated.model_copy(update={"evidence_balance": self.compute_balance(updated)})

    def unlink_evidence(
        self,
        theory: WorkingTheory,
        claim_id: str,
    ) -> WorkingTheory:
        """Remove a claim link from a theory.

        If no link exists for the given claim_id, the theory is returned
        unchanged. Balance is recomputed after removal.

        Args:
            theory: The theory to remove the link from.
            claim_id: The ID of the claim to unlink.

        Returns:
            Updated WorkingTheory with the link removed and balance recomputed.
        """
        filtered = [lnk for lnk in theory.evidence_links if lnk.claim_id != claim_id]
        if len(filtered) == len(theory.evidence_links):
            # Nothing was removed
            return theory

        updated = theory.model_copy(
            update={"evidence_links": filtered, "last_updated": _now_iso()}
        )
        return updated.model_copy(update={"evidence_balance": self.compute_balance(updated)})

    # ------------------------------------------------------------------
    # Theory comparison
    # ------------------------------------------------------------------

    def compare_theories(
        self,
        theory_a: WorkingTheory,
        theory_b: WorkingTheory,
        claims: dict[str, Claim] | None = None,
    ) -> TheoryComparison:
        """Compare two theories side-by-side via structural evidence diffing.

        Identifies which claims are shared, unique to each theory, or
        conflicting (same claim linked with different relationships). The
        verdict_hint is a factual structural observation — never a credibility
        or truth judgment. No LLM is involved; this is pure data diffing.

        Args:
            theory_a: First theory to compare.
            theory_b: Second theory to compare.
            claims: Optional claim lookup dict (id → Claim) for richer output.
                    When provided, enables primary-source count in verdict_hint.

        Returns:
            A TheoryComparison with shared/unique/conflicting evidence sets
            and a structural verdict_hint.
        """
        # Build claim_id → link maps for both theories
        map_a: dict[str, TheoryEvidenceLink] = {
            lnk.claim_id: lnk for lnk in theory_a.evidence_links
        }
        map_b: dict[str, TheoryEvidenceLink] = {
            lnk.claim_id: lnk for lnk in theory_b.evidence_links
        }

        ids_a = set(map_a.keys())
        ids_b = set(map_b.keys())
        ids_both = ids_a & ids_b

        # Partition shared claims into true-shared vs conflicting
        shared_evidence: list[str] = []
        conflicting: list[ConflictingEvidence] = []

        for cid in ids_both:
            rel_a = map_a[cid].relationship.lower()
            rel_b = map_b[cid].relationship.lower()
            if rel_a == rel_b:
                shared_evidence.append(cid)
            else:
                conflicting.append(
                    ConflictingEvidence(
                        claim_id=cid,
                        relationship_to_a=rel_a,
                        relationship_to_b=rel_b,
                        strength_for_a=map_a[cid].strength,
                        strength_for_b=map_b[cid].strength,
                    )
                )

        unique_to_a = sorted(ids_a - ids_b)
        unique_to_b = sorted(ids_b - ids_a)

        # Generate a structural verdict_hint
        verdict_hint = self._build_verdict_hint(
            theory_a, theory_b, map_a, map_b, conflicting, claims
        )

        return TheoryComparison(
            theory_a_id=theory_a.id,
            theory_b_id=theory_b.id,
            theory_a_statement=theory_a.statement,
            theory_b_statement=theory_b.statement,
            shared_evidence=sorted(shared_evidence),
            unique_to_a=unique_to_a,
            unique_to_b=unique_to_b,
            conflicting=conflicting,
            verdict_hint=verdict_hint,
        )

    def _build_verdict_hint(
        self,
        theory_a: WorkingTheory,
        theory_b: WorkingTheory,
        map_a: dict[str, TheoryEvidenceLink],
        map_b: dict[str, TheoryEvidenceLink],
        conflicting: list[ConflictingEvidence],
        claims: dict[str, Claim] | None,
    ) -> str:
        """Generate a factual structural observation comparing two theories.

        Selects the most informative single observation based on available
        data. Never makes credibility or truth judgments.

        Args:
            theory_a: First theory.
            theory_b: Second theory.
            map_a: claim_id → link map for theory A.
            map_b: claim_id → link map for theory B.
            conflicting: List of conflicting evidence entries.
            claims: Optional claim lookup for primary-source counting.

        Returns:
            A single descriptive structural observation string.
        """
        n_conflict = len(conflicting)

        if n_conflict > 0:
            return f"{n_conflict} claim(s) conflict between these theories."

        bal_a = theory_a.evidence_balance.balance_ratio
        bal_b = theory_b.evidence_balance.balance_ratio

        if abs(bal_a - bal_b) >= 0.05:
            stronger, weaker = ("A", "B") if bal_a > bal_b else ("B", "A")
            ratio_stronger = bal_a if bal_a > bal_b else bal_b
            ratio_weaker = bal_b if bal_a > bal_b else bal_a
            return (
                f"Theory {stronger} has stronger evidence support "
                f"({ratio_stronger:.0%} vs {ratio_weaker:.0%})."
            )

        if claims is not None:
            def _primary_count(link_map: dict[str, TheoryEvidenceLink]) -> int:
                count = 0
                for cid, lnk in link_map.items():
                    if lnk.relationship.lower() == "supports":
                        claim = claims.get(cid)
                        if claim is not None and len(claim.source_refs) > 0:
                            count += 1
                return count

            primary_a = _primary_count(map_a)
            primary_b = _primary_count(map_b)
            diff = primary_a - primary_b
            if diff != 0:
                more_label = "A" if diff > 0 else "B"
                return (
                    f"Theory {more_label} has {abs(diff)} more "
                    f"primary-source-backed claim(s)."
                )

        count_a = len(map_a)
        count_b = len(map_b)
        if count_a != count_b:
            more_label = "A" if count_a > count_b else "B"
            return (
                f"Theory {more_label} has {abs(count_a - count_b)} more "
                f"linked claim(s) ({count_a} vs {count_b})."
            )

        return (
            f"Both theories share {len(map_a)} linked claim(s) with no structural differences."
        )
