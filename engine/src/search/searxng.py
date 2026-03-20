"""SearXNG search provider for the search provider abstraction.

SearXNG is a privacy-respecting metasearch engine that aggregates results
from multiple search engines. This provider uses the SearXNG instance's
JSON output format.

API: GET {SEARXNG_URL}/search?q={query}&format=json
Docs: https://docs.searxng.org/
"""
from __future__ import annotations

import os
from typing import Any

import httpx

from .provider import BaseSearchProvider
from .types import RateLimited, SearchResult, Unavailable


class SearXNGProvider(BaseSearchProvider):
    """SearXNG metasearch engine provider.

    SearXNG is a self-hostable metasearch engine that aggregates results
    from multiple upstream search providers without tracking users.

    Environment variables:
        SEARXNG_URL: Base URL of the SearXNG instance (default: http://searxng:8080)
    """

    DEFAULT_URL = "http://searxng:8080"
    DEFAULT_ENGINES = "google,duckduckgo,brave"
    DEFAULT_LANGUAGE = "en"

    def __init__(
        self,
        url: str | None = None,
        engines: str | None = None,
        language: str | None = None,
    ) -> None:
        """Initialize the SearXNG provider.

        Args:
            url: Base URL of the SearXNG instance. If None, reads from
                 SEARXNG_URL environment variable (default: http://searxng:8080).
            engines: Comma-separated list of search engines to query.
                     If None, uses default (google,duckduckgo,brave).
            language: Language code for search results (default: en).
        """
        self._url = url or os.environ.get("SEARXNG_URL", self.DEFAULT_URL)
        self._engines = engines or self.DEFAULT_ENGINES
        self._language = language or self.DEFAULT_LANGUAGE

    @property
    def name(self) -> str:
        """Return the provider name."""
        return "searxng"

    async def _search_impl(self, query: str, max_results: int) -> list[SearchResult]:
        """Execute a search against the SearXNG instance.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.

        Returns:
            List of SearchResult objects.

        Raises:
            RateLimited: When SearXNG returns a 429 response.
            Unavailable: When the SearXNG instance is unreachable,
                         returns an unexpected status code, or
                         produces a malformed response.
        """
        params: dict[str, Any] = {
            "q": query,
            "format": "json",
            "language": self._language,
            "engines": self._engines,
        }

        try:
            async with httpx.AsyncClient() as client:
                response = await client.get(
                    f"{self._url}/search",
                    params=params,
                    timeout=30.0,
                )
        except httpx.TimeoutException as e:
            raise Unavailable(
                f"SearXNG request timed out after 30s: {e}",
                provider=self.name,
            ) from e
        except httpx.RequestError as e:
            raise Unavailable(
                f"SearXNG request failed: {e}",
                provider=self.name,
            ) from e

        if response.status_code == 429:
            raise RateLimited(
                f"SearXNG rate limit exceeded: {response.text}",
                provider=self.name,
            )
        elif response.status_code >= 400:
            raise Unavailable(
                f"SearXNG returned status {response.status_code}: {response.text}",
                provider=self.name,
            )

        try:
            data = response.json()
        except Exception as e:
            raise Unavailable(
                f"Failed to parse SearXNG JSON response: {e}",
                provider=self.name,
            ) from e

        return self._parse_response(data, max_results)

    def _parse_response(self, data: dict[str, Any], max_results: int) -> list[SearchResult]:
        """Parse SearXNG JSON response into SearchResult objects.

        Args:
            data: JSON response from SearXNG.
            max_results: Maximum number of results to return.

        Returns:
            List of SearchResult objects.
        """
        results: list[SearchResult] = []
        raw_results = data.get("results", [])

        for item in raw_results[:max_results]:
            url = item.get("url", "")
            title = item.get("title", "")
            snippet = item.get("content", "")

            if url:  # Skip entries without a URL
                results.append(
                    SearchResult(
                        url=url,
                        title=title,
                        snippet=snippet,
                    )
                )

        return results


# Convenience factory for testing with env vars
def create_searxng_provider(
    engines: str | None = None,
    language: str | None = None,
) -> SearXNGProvider:
    """Create a SearXNGProvider from environment variables.

    Args:
        engines: Comma-separated list of search engines to query.
        language: Language code for search results.

    Returns:
        Configured SearXNGProvider instance.
    """
    return SearXNGProvider(engines=engines, language=language)
