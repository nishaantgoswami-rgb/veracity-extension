"""Brave Search API provider for the search provider abstraction."""

import os
from typing import Any

import httpx

from .provider import BaseSearchProvider
from .types import AuthFailed, RateLimited, SearchResult, Unavailable


class BraveSearchProvider(BaseSearchProvider):
    """Brave Search API provider.

    Implements the SearchProvider protocol using the Brave Search API.
    API docs: https://brave.com/search/api/

    Environment variables:
        BRAVE_SEARCH_API_KEY: Your Brave Search API subscription token.
    """

    BASE_URL = "https://api.search.brave.com/res/v1/web/search"

    def __init__(self, api_key: str | None = None):
        """Initialize the Brave Search provider.

        Args:
            api_key: Brave Search API subscription token. If None, reads from
                     BRAVE_SEARCH_API_KEY environment variable.
        """
        self._api_key = api_key or os.environ.get("BRAVE_SEARCH_API_KEY", "")
        if not self._api_key:
            raise ValueError(
                "BRAVE_SEARCH_API_KEY environment variable is not set. "
                "Get your API key at https://brave.com/search/api/"
            )

    @property
    def name(self) -> str:
        """Return the provider name."""
        return "brave"

    async def _search_impl(self, query: str, max_results: int) -> list[SearchResult]:
        """Execute a Brave Search API request.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.

        Returns:
            List of SearchResult objects.

        Raises:
            RateLimited: When Brave returns a 429 response.
            AuthFailed: When authentication fails (401 or invalid API key).
            Unavailable: When the API is unreachable or returns an unexpected error.
        """
        headers = {
            "Accept": "application/json",
            "X-Subscription-Token": self._api_key,
        }
        params = {
            "q": query,
            "count": max_results,
        }

        try:
            async with httpx.AsyncClient() as client:
                response = await client.get(
                    self.BASE_URL,
                    headers=headers,
                    params=params,
                    timeout=30.0,
                )
        except httpx.TimeoutException as e:
            raise Unavailable(f"Brave Search API timed out: {e}", provider=self.name) from e
        except httpx.RequestError as e:
            raise Unavailable(f"Brave Search API request failed: {e}", provider=self.name) from e

        if response.status_code == 429:
            raise RateLimited(
                f"Brave Search API rate limit exceeded: {response.text}",
                provider=self.name,
            )
        elif response.status_code == 401:
            raise AuthFailed(
                f"Brave Search API authentication failed: {response.text}",
                provider=self.name,
            )
        elif response.status_code != 200:
            raise Unavailable(
                f"Brave Search API returned status {response.status_code}: {response.text}",
                provider=self.name,
            )

        data = response.json()
        return self._parse_response(data)

    def _parse_response(self, data: dict[str, Any]) -> list[SearchResult]:
        """Parse Brave Search API response into SearchResult objects.

        Args:
            data: JSON response from Brave Search API.

        Returns:
            List of SearchResult objects.
        """
        results: list[SearchResult] = []
        web_results = data.get("web", {}).get("results", [])

        for item in web_results:
            # Brave Search returns results with url, title, and description fields
            url = item.get("url", "")
            title = item.get("title", "")
            snippet = item.get("description", "")

            if url:  # Only include results with a valid URL
                results.append(
                    SearchResult(
                        url=url,
                        title=title,
                        snippet=snippet,
                    )
                )

        return results
