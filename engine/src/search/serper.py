"""Serper.dev search provider.

Serper provides Google search results via API.
API: POST https://google.serper.dev/search
Auth: X-API-KEY header
Docs: https://serper.dev/docs
"""

from __future__ import annotations

import os
from typing import TYPE_CHECKING

import httpx

from .provider import BaseSearchProvider
from .types import AuthFailed, RateLimited, SearchResult, Unavailable

if TYPE_CHECKING:
    pass


class SerperProvider(BaseSearchProvider):
    """Serper.dev Google search API provider.

    Requires SERPER_API_KEY environment variable.
    API: POST https://google.serper.dev/search
    """

    BASE_URL = "https://google.serper.dev"
    DEFAULT_GL = "us"
    DEFAULT_HL = "en"

    def __init__(
        self,
        api_key: str | None = None,
        gl: str = DEFAULT_GL,
        hl: str = DEFAULT_HL,
    ) -> None:
        """Initialize Serper provider.

        Args:
            api_key: Serper API key. If not provided, reads from SERPER_API_KEY env var.
            gl: Geographic location code (default: "us").
            hl: Host language code (default: "en").
        """
        self._api_key = api_key or os.environ.get("SERPER_API_KEY", "")
        self._gl = gl
        self._hl = hl

        if not self._api_key:
            raise ValueError(
                "SERPER_API_KEY environment variable is required. "
                "Get your API key at https://serper.dev"
            )

    @property
    def name(self) -> str:
        """Return the provider name."""
        return "serper"

    async def _search_impl(self, query: str, max_results: int) -> list[SearchResult]:
        """Execute search against Serper API.

        Args:
            query: The search query string.
            max_results: Maximum number of results to return.

        Returns:
            List of SearchResult objects.

        Raises:
            RateLimited: When Serper returns 429.
            AuthFailed: When API key is invalid or missing.
            Unavailable: When API is unreachable or returns unexpected error.
        """
        headers = {
            "X-API-KEY": self._api_key,
            "Content-Type": "application/json",
        }

        payload = {
            "q": query,
            "num": max_results,
            "gl": self._gl,
            "hl": self._hl,
        }

        async with httpx.AsyncClient() as client:
            try:
                response = await client.post(
                    f"{self.BASE_URL}/search",
                    json=payload,
                    headers=headers,
                    timeout=30.0,
                )
            except httpx.TimeoutException as e:
                raise Unavailable(
                    f"Serper API request timed out: {e}",
                    provider=self.name,
                ) from e
            except httpx.RequestError as e:
                raise Unavailable(
                    f"Serper API request failed: {e}",
                    provider=self.name,
                ) from e

            # Handle specific status codes
            if response.status_code == 429:
                raise RateLimited(
                    "Serper rate limit exceeded. Try again later.",
                    provider=self.name,
                )
            elif response.status_code == 401:
                raise AuthFailed(
                    "Invalid Serper API key. Check your SERPER_API_KEY.",
                    provider=self.name,
                )
            elif response.status_code == 403:
                raise AuthFailed(
                    "Serper API access forbidden. Check your subscription status.",
                    provider=self.name,
                )
            elif response.status_code >= 400:
                raise Unavailable(
                    f"Serper API returned error {response.status_code}: {response.text}",
                    provider=self.name,
                )

            try:
                data = response.json()
            except Exception as e:
                raise Unavailable(
                    f"Failed to parse Serper response: {e}",
                    provider=self.name,
                ) from e

        # Extract organic results
        organic_results = data.get("organic", [])

        # Handle empty results gracefully
        if not organic_results:
            return []

        return [
            SearchResult(
                url=result.get("link", ""),
                title=result.get("title", ""),
                snippet=result.get("snippet", ""),
            )
            for result in organic_results[:max_results]
            if result.get("link")  # Skip entries without URL
        ]


# Convenience factory for testing with env var
def create_serper_provider(
    gl: str = "us",
    hl: str = "en",
) -> SerperProvider:
    """Create a SerperProvider from environment variables.

    Args:
        gl: Geographic location code (default: "us").
        hl: Host language code (default: "en").

    Returns:
        Configured SerperProvider instance.

    Raises:
        ValueError: If SERPER_API_KEY is not set.
    """
    return SerperProvider(gl=gl, hl=hl)
