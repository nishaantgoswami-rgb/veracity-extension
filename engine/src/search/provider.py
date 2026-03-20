"""SearchProvider protocol for the Veracity search abstraction."""
from typing import Protocol

from .types import SearchResults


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
