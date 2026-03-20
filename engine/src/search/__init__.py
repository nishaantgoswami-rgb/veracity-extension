"""Search provider abstraction package.

This package provides a provider-agnostic interface for web search operations.
All search providers implement the SearchProvider protocol.

Example:
    from src.search import SearchProvider, SearchResults

    async def my_search(provider: SearchProvider, query: str) -> SearchResults:
        return await provider.search(query, max_results=10)
"""
from .brave import BraveSearchProvider
from .provider import BaseSearchProvider, SearchProvider
from .types import (
    AuthFailed,
    ProviderError,
    RateLimited,
    SearchResult,
    SearchResults,
    Unavailable,
)

__all__ = [
    # Protocol
    "SearchProvider",
    # Base class
    "BaseSearchProvider",
    # Providers
    "BraveSearchProvider",
    # Models
    "SearchResult",
    "SearchResults",
    # Exceptions
    "ProviderError",
    "RateLimited",
    "AuthFailed",
    "Unavailable",
]
