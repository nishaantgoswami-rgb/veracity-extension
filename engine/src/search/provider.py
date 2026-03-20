"""SearchProvider protocol for the Veracity search abstraction."""
from abc import abstractmethod
from typing import Protocol

from .types import SearchResult, SearchResults


class SearchProvider(Protocol):
    """Protocol for search providers.

    All search providers must implement this interface.
    Providers handle their own errors and should raise appropriate
    exceptions (or ProviderError subtypes) when failures occur.
    """

    @property
    def name(self) -> str:
        """Return the provider name (e.g., 'searxng', 'serper')."""
        ...

    async def search(
        self,
        query: str,
        *,
        max_results: int = 10,
        language: str | None = None,
    ) -> SearchResults:
        """Execute a search query and return results.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.
            language: Optional language code (e.g., 'en', 'zh').

        Returns:
            SearchResults containing the matched results and metadata.

        Raises:
            ProviderError: If the search fails.
        """
        ...


class BaseSearchProvider:
    """Abstract base class for search providers.

    Providers inheriting from this class must implement `_search_impl()`
    to perform the actual search and return raw SearchResult objects.
    The `search()` method handles the common logic of wrapping results
    in a SearchResults container.

    Attributes:
        name: The provider name (e.g., 'brave', 'serper').
    """

    @property
    def name(self) -> str:
        """Return the provider name."""
        raise NotImplementedError

    @abstractmethod
    async def _search_impl(self, query: str, max_results: int) -> list[SearchResult]:
        """Perform the actual search and return raw results.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.

        Returns:
            List of SearchResult objects from the provider.

        Raises:
            ProviderError: If the search fails.
        """
        ...

    async def search(
        self,
        query: str,
        *,
        max_results: int = 10,
        language: str | None = None,
    ) -> SearchResults:
        """Execute a search query and return results.

        This method calls `_search_impl()` to get raw results and wraps
        them in a SearchResults container with query and provider metadata.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.
            language: Optional language code (ignored by base implementation).

        Returns:
            SearchResults containing the matched results and metadata.

        Raises:
            ProviderError: If the search fails.
        """
        results = await self._search_impl(query, max_results)
        return SearchResults(
            results=results,
            query=query,
            provider=self.name,
        )
