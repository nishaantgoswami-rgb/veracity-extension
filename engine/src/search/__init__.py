"""Search provider abstraction for Veracity.

Provides a provider-agnostic interface for web search with pluggable
backends (SearXNG, Serper.dev, Brave Search, etc.).
"""
from .brave import BraveSearchProvider
from .provider import BaseSearchProvider, SearchProvider
from .searxng import SearXNGProvider
from .types import (
    AuthFailed,
    ProviderError,
    RateLimited,
    SearchResult,
    SearchResults,
    Unavailable,
)

__all__ = [
    "SearchProvider",
    # Base class
    "BaseSearchProvider",
    # Providers
    "SearXNGProvider",
    "BraveSearchProvider",
    # Models
    "SearchResult",
    "SearchResults",
    "ProviderError",
    # Error types
    "AuthFailed",
    "RateLimited",
    "Unavailable",
]
