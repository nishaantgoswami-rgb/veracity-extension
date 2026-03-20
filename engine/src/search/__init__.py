"""Search provider abstraction for Veracity.

Provides a provider-agnostic interface for web search with pluggable
backends (SearXNG, Serper.dev, Brave Search, etc.).
"""

from .brave import BraveSearchProvider
from .chain import (
    PROVIDER_NAMES,
    SearchChain,
    build_search_chain,
    get_search_provider,
    reset_search_chain,
)
from .provider import BaseSearchProvider, SearchProvider
from .searxng import SearXNGProvider
from .serper import SerperProvider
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
    "SearXNGProvider",
    "SerperProvider",
    # Models
    "SearchResult",
    "SearchResults",
    # Exceptions
    "ProviderError",
    "RateLimited",
    "AuthFailed",
    "Unavailable",
    # Chain
    "SearchChain",
    "build_search_chain",
    "get_search_provider",
    "reset_search_chain",
    "PROVIDER_NAMES",
]
