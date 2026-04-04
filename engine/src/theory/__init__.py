"""Theory management package for the investigation engine."""

from .manager import ConflictingEvidence, TheoryComparison, TheoryManager
from .routes import router

__all__ = ["ConflictingEvidence", "TheoryComparison", "TheoryManager", "router"]
