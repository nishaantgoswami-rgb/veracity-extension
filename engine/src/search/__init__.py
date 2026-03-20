"""Search provider abstraction for Veracity.

Provides a provider-agnostic interface for web search with pluggable
backends (SearXNG, Serper.dev, Brave Search, etc.).
"""

from .provider import SearchProvider
from .searxng import SearXNGProvider
from .types import ProviderError, SearchResult, SearchResults

__all__ = [
    "SearchProvider",
    "SearXNGProvider",
    "SearchResult",
    "SearchResults",
    "ProviderError",
]
