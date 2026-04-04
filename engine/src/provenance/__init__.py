"""Provenance package for the Veracity investigation engine.

Exports the core data structures for recursive provenance tracing,
the CitationExtractor used to identify citation links in HTML pages,
and the ProvenanceTracer that builds the full provenance DAG.
"""

from .citation_extractor import CitationExtractor
from .models import (
    CitationLink,
    ConvergencePoint,
    ProvenanceDAG,
    ProvenanceEdge,
    ProvenanceNode,
)
from .routes import TraceProvenanceRequest, router
from .tracer import ProvenanceTracer

__all__ = [
    "CitationExtractor",
    "CitationLink",
    "ConvergencePoint",
    "ProvenanceDAG",
    "ProvenanceEdge",
    "ProvenanceNode",
    "ProvenanceTracer",
    "TraceProvenanceRequest",
    "router",
]
