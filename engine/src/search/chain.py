"""Provider fallback chain and factory for search providers.

This module provides the SearchChain class for trying multiple providers
in sequence until one succeeds, and a factory function for building the
chain from configuration. Includes optional TTL-based result caching.
"""

from __future__ import annotations

import logging
from typing import TYPE_CHECKING

from ..config import settings
from .brave import BraveSearchProvider
from .cache import SearchCache, get_cache
from .provider import BaseSearchProvider
from .searxng import SearXNGProvider
from .serper import SerperProvider
from .types import AuthFailed, RateLimited, SearchResults, Unavailable

if TYPE_CHECKING:
    pass

logger = logging.getLogger(__name__)

# Provider registry for instantiation
_PROVIDER_CLASSES: dict[str, type[BaseSearchProvider]] = {
    "searxng": SearXNGProvider,
    "serper": SerperProvider,
    "brave": BraveSearchProvider,
}

# Valid provider names
PROVIDER_NAMES = list(_PROVIDER_CLASSES.keys())


def _create_provider(name: str) -> BaseSearchProvider | None:
    """Create a search provider instance by name.

    Args:
        name: Provider name (searxng, serper, brave).

    Returns:
        Provider instance if successfully created, None if AuthFailed
        (missing API key).

    Raises:
        ValueError: If the provider name is unknown.
    """
    if name not in _PROVIDER_CLASSES:
        raise ValueError(
            f"Unknown search provider: {name}. "
            f"Available providers: {', '.join(PROVIDER_NAMES)}"
        )

    provider_class = _PROVIDER_CLASSES[name]

    try:
        return provider_class()
    except (AuthFailed, ValueError) as e:
        # AuthFailed: missing API key - skip silently
        # ValueError: invalid configuration - skip silently
        logger.debug("Skipping provider %s: %s", name, e)
        return None


class SearchChain:
    """Search provider chain that tries providers in order until one succeeds.

    The chain maintains a list of providers and iterates through them on each
    search request. If a provider raises RateLimited or Unavailable, the chain
    logs a warning and tries the next provider. Providers that raise AuthFailed
    are removed from the chain at initialization.

    The chain includes optional TTL-based result caching via SearchCache.
    Cache hits are returned immediately without querying providers.
    Cache misses proceed to the provider chain as normal.

    Usage:
        chain = SearchChain([serper_provider, brave_provider])
        results = await chain.search("query")
    """

    def __init__(
        self,
        providers: list[BaseSearchProvider],
        cache: SearchCache | None = None,
    ) -> None:
        """Initialize the search chain with a list of providers.

        Args:
            providers: Ordered list of search providers to try in sequence.
            cache: Optional SearchCache instance for result caching.
                   If None, uses the module-level cache singleton.
        """
        self._providers = providers
        self._provider_names = [p.name for p in providers]
        self._cache = cache

    @property
    def cache(self) -> SearchCache:
        """Return the cache instance, creating if needed."""
        if self._cache is None:
            self._cache = get_cache()
        return self._cache

    @property
    def has_cache(self) -> bool:
        """Return True if caching is enabled."""
        return self._cache is not None or get_cache().size >= 0

    @property
    def names(self) -> list[str]:
        """Return the names of providers in the chain."""
        return self._provider_names

    @property
    def is_empty(self) -> bool:
        """Return True if the chain has no providers."""
        return len(self._providers) == 0

    def __len__(self) -> int:
        """Return the number of providers in the chain."""
        return len(self._providers)

    async def search(self, query: str, max_results: int = 10) -> SearchResults:
        """Search using the first available provider in the chain.

        Checks the cache first. On cache miss, tries each provider in order
        until one succeeds. If a provider raises RateLimited or Unavailable,
        logs a warning and tries the next provider. Results are cached for
        subsequent requests.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return (default: 10).

        Returns:
            SearchResults from cache or the first successful provider.

        Raises:
            RateLimited: When all providers are rate limited.
            Unavailable: When all providers are unavailable.
            ProviderError: When all providers fail with other errors.
        """
        # Check cache first
        cached = self.cache.get(query, max_results)
        if cached is not None:
            return cached

        # Cache miss - try providers
        last_error: Exception | None = None

        for i, provider in enumerate(self._providers):
            try:
                results = await provider.search(query, max_results)
                if i > 0:
                    # Log which fallback provider succeeded
                    logger.info(
                        "Search succeeded using fallback provider '%s' "
                        "(attempt %d of %d)",
                        provider.name,
                        i + 1,
                        len(self._providers),
                    )

                # Cache the results
                self.cache.set(query, max_results, results)

                return results
            except RateLimited as e:
                logger.warning(
                    "Provider '%s' rate limited, trying next provider: %s",
                    provider.name,
                    e,
                )
                last_error = e
            except Unavailable as e:
                logger.warning(
                    "Provider '%s' unavailable, trying next provider: %s",
                    provider.name,
                    e,
                )
                last_error = e
            except Exception as e:
                # Catch-all for unexpected errors - treat as unavailable
                logger.warning(
                    "Provider '%s' failed with unexpected error, trying next: %s",
                    provider.name,
                    e,
                )
                last_error = e

        # All providers failed
        if last_error is not None:
            raise last_error

        # This shouldn't happen if is_empty is checked before calling search
        raise RuntimeError("SearchChain.search called on empty chain")


def build_search_chain(config: str | None = None) -> SearchChain:
    """Build a search chain from a comma-separated list of provider names.

    Creates provider instances in the order specified. Providers that raise
    AuthFailed (missing API key) are silently skipped. If no valid providers
    are available, returns an empty chain.

    Args:
        config: Comma-separated provider names (e.g., "serper,brave,searxng").
                If None, uses settings.search_providers from config.

    Returns:
        SearchChain with available providers in the specified order.

    Examples:
        # Use default from settings
        chain = build_search_chain()

        # Explicit provider order
        chain = build_search_chain("serper,brave,searxng")

        # Single provider
        chain = build_search_chain("searxng")
    """
    if config is None:
        config = settings.search_providers

    # Parse provider names
    provider_names = [name.strip().lower() for name in config.split(",") if name.strip()]

    if not provider_names:
        logger.warning("No search providers configured, returning empty chain")
        return SearchChain([])

    # Validate provider names
    unknown = [n for n in provider_names if n not in PROVIDER_NAMES]
    if unknown:
        logger.warning(
            "Unknown search providers in config: %s. "
            "Available: %s. These will be skipped.",
            ", ".join(unknown),
            ", ".join(PROVIDER_NAMES),
        )

    # Create providers, filtering out those with missing API keys
    providers: list[BaseSearchProvider] = []
    for name in provider_names:
        if name not in PROVIDER_NAMES:
            continue
        provider = _create_provider(name)
        if provider is not None:
            providers.append(provider)

    if not providers:
        logger.warning(
            "No valid search providers available. "
            "Check that required API keys are set: "
            "SEARXNG_URL, SERPER_API_KEY, BRAVE_SEARCH_API_KEY"
        )

    logger.info(
        "Search chain initialized with providers: %s",
        ", ".join(p.name for p in providers) or "(none)",
    )

    return SearchChain(providers)


# Module-level singleton for the configured search chain
_search_chain: SearchChain | None = None


def get_search_provider() -> SearchChain:
    """Get the module-level configured search chain.

    The chain is built lazily on first call and cached for subsequent calls.
    Uses settings.search_providers from config.

    Returns:
        SearchChain with available providers in the configured order.

    Note:
        This is a convenience function for simple use cases. For more control
        over provider configuration, use build_search_chain() directly.
    """
    global _search_chain
    if _search_chain is None:
        _search_chain = build_search_chain()
    return _search_chain


def reset_search_chain() -> None:
    """Reset the module-level search chain.

    This forces the next call to get_search_provider() to rebuild the chain
    from configuration. Useful for testing or when environment variables
    have changed.
    """
    global _search_chain
    _search_chain = None
