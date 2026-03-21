"""Repository layer for database access."""
from .inquiry_repo import InquiryRepository
from .investigation_repo import InvestigationRepository

__all__ = ["InquiryRepository", "InvestigationRepository"]
