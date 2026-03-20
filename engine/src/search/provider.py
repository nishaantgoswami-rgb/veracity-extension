"""SearchProvider protocol defining the interface for search providers."""

from abc import ABC, abstractmethod
from typing import Protocol, runtime_checkable

from .types import SearchResult, SearchResults


@runtime_checkable
class SearchProvider(Protocol):
    """Protocol for search providers.

    All search providers must implement this interface.
    Providers are responsible for:
    - Making HTTP requests to their respective APIs
    - Handling provider-specific errors and raising appropriate ProviderError subtypes
    - Converting raw API responses into SearchResults format
    """

    @property
    def name(self) -> str:
        """Return the provider name (e.g., 'searxng', 'serper', 'brave')."""
        ...

    async def search(self, query: str, max_results: int = 10) -> SearchResults:
        """Search for the given query and return results.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return (default 10).

        Returns:
            SearchResults containing the list of results, query echo, and provider name.

        Raises:
            RateLimited: When the provider returns a 429 response.
            AuthFailed: When authentication with the provider fails.
            Unavailable: When the provider is unreachable or returns an unexpected error.
        """
        ...


class BaseSearchProvider(ABC):
    """Base class providing common functionality for search providers.

    Subclasses must implement the _search_impl method.
    """

    @property
    @abstractmethod
    def name(self) -> str:
        """Return the provider name."""
        ...

    async def search(self, query: str, max_results: int = 10) -> SearchResults:
        """Search using the provider's implementation.

        This method wraps _search_impl to provide consistent error handling
        and result formatting.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.

        Returns:
            SearchResults with the provider's name.
        """
        results = await self._search_impl(query, max_results)
        return SearchResults(
            results=results,
            query=query,
            provider_name=self.name,
        )

    @abstractmethod
    async def _search_impl(self, query: str, max_results: int) -> list[SearchResult]:
        """Provider-specific search implementation.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.

        Returns:
            List of SearchResult objects.

        Raises:
            RateLimited: When rate limited by the provider.
            AuthFailed: When authentication fails.
            Unavailable: When the provider is unavailable.
        """
        ...
