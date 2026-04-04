"""Provenance DAG data models for the Veracity investigation engine.

This module defines the data structures for recursive provenance tracing —
the process of following a claim back through intermediaries to its original
primary sources.

Key principle: NO credibility judgments. These models capture structural facts
only (who cited whom, what was the text, how deep in the chain) and leave
evaluation entirely to the user.
"""

import hashlib
from datetime import datetime, timezone

from pydantic import BaseModel, Field

from engine.src.models.enums import EdgeRelationship, ConvergenceSignificance


class ProvenanceNode(BaseModel):
    """A node in the provenance DAG representing a single source document.

    Each node is a page or document encountered while tracing a claim back
    to its origins. Depth 0 is the article that made the claim; each hop
    toward a primary source increments the depth.

    The credibility_indicators field contains ONLY structural facts:
    - has_byline: bool — whether the source names an author
    - has_date: bool — whether the source carries a publication date
    - domain_type: str — derived from URL patterns (e.g. "gov", "edu", "news")
    - citation_count: int — how many other nodes cite this one
    These are never converted into a score or judgment by the system.
    """

    id: str
    url: str
    title: str
    source_type: str  # Uses SourceType enum values; kept str for flexibility
    is_primary: bool  # Structural classification: no outgoing citation edges
    published_date: str | None = None
    author: str | None = None
    depth: int  # Hops from the queried claim; 0 = the article itself
    excerpt: str  # Excerpt from the child node establishing this node's role
    credibility_indicators: dict = Field(default_factory=dict)

    @staticmethod
    def make_id(url: str) -> str:
        """Return a deterministic node ID for a URL.

        Uses the first 16 hex characters (64 bits) of the SHA-256 digest,
        prefixed with "pn-". 64 bits keeps collision probability below 0.1%
        even at billions of unique URLs.
        """
        digest = hashlib.sha256(url.encode()).hexdigest()
        return f"pn-{digest[:16]}"


class ProvenanceEdge(BaseModel):
    """A directed edge in the provenance DAG: child cites parent.

    source_id is the citing node (closer to the original claim).
    target_id is the cited node (closer to the primary source).

    The relationship describes how the citation is made, and the excerpt
    records the text that establishes the link so it can be shown to users.
    """

    source_id: str  # The citing node (child)
    target_id: str  # The cited node (parent / deeper source)
    relationship: EdgeRelationship = EdgeRelationship.CITES
    excerpt: str  # Text from source that establishes this citation
    confidence: float = Field(default=1.0, ge=0.0, le=1.0)


class ConvergencePoint(BaseModel):
    """A node where multiple independent citation paths meet.

    Convergence points are significant because they indicate that separate
    intermediaries all ultimately trace back to the same source — which may
    mean that source is load-bearing for the claim being investigated.

    Significance thresholds (structural, not evaluative):
    - "high"   — 5 or more incoming paths
    - "medium" — 3 or 4 incoming paths
    - "low"    — exactly 2 incoming paths
    """

    node_id: str
    incoming_paths: int
    path_sources: list[str] = Field(default_factory=list)  # Originating article IDs
    significance: ConvergenceSignificance = ConvergenceSignificance.LOW


class ProvenanceDAG(BaseModel):
    """The full provenance graph for a single claim.

    Represents the complete directed acyclic graph traced from the claim
    back through intermediary sources toward primary documents. The graph
    captures only structural facts about the citation chain — it makes no
    claims about whether those sources are trustworthy.

    root_nodes are node IDs with no outgoing edges (i.e. nodes that cite
    no one else, treated as primary sources in the trace).

    dead_ends are node IDs that appear to have sources they should cite
    (e.g. "according to a study") but no citation was found or followed.
    """

    claim_id: str
    claim_text: str
    nodes: list[ProvenanceNode] = Field(default_factory=list)
    edges: list[ProvenanceEdge] = Field(default_factory=list)
    root_nodes: list[str] = Field(default_factory=list)  # Node IDs: no outgoing edges
    convergence_points: list[ConvergencePoint] = Field(default_factory=list)
    dead_ends: list[str] = Field(default_factory=list)  # Node IDs with unresolved citations
    max_depth: int = 0
    trace_timestamp: str = Field(
        default_factory=lambda: datetime.now(timezone.utc).isoformat()
    )

    def node_by_id(self, node_id: str) -> ProvenanceNode | None:
        """Return the node with the given ID, or None if not found."""
        for node in self.nodes:
            if node.id == node_id:
                return node
        return None


class CitationLink(BaseModel):
    """An individual citation extracted from a page during provenance tracing.

    This is the raw output of the citation extraction step before it is
    resolved into a ProvenanceNode and ProvenanceEdge. is_citation indicates
    whether the LLM determined this hyperlink is a substantive citation (vs.
    navigation, advertising, or unrelated links).
    """

    url: str
    anchor_text: str
    context: str  # Surrounding text from the page
    is_citation: bool  # LLM-determined: substantive citation vs other link
    confidence: float = Field(default=1.0, ge=0.0, le=1.0)
