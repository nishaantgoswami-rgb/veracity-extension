"""SearXNG search provider."""
import logging
import os
from typing import Any

import httpx

from .types import ProviderError, SearchResult, SearchResults

logger = logging.getLogger(__name__)


class SearXNGProvider:
    """Search provider for SearXNG instances.

    Wraps HTTP calls to a SearXNG instance and maps responses
    to the standard SearchResult type.

    Configuration:
        SEARXNG_URL: Base URL of the SearXNG instance (default: http://searxng:8080)
    """

    name: str = "searxng"

    def __init__(
        self,
        *,
        searxng_url: str | None = None,
        timeout: float = 30.0,
        engines: list[str] | None = None,
    ) -> None:
        """Initialize the SearXNG provider.

        Args:
            searxng_url: Base URL of the SearXNG instance.
                        Defaults to SEARXNG_URL env var or http://searxng:8080.
            timeout: Request timeout in seconds.
            engines: List of engine names to use (e.g., ['google', 'duckduckgo']).
        """
        self.searxng_url = (
            searxng_url
            or os.environ.get("SEARXNG_URL", "http://searxng:8080")
        )
        self.timeout = timeout
        self.engines = engines or ["google", "duckduckgo", "brave"]

    async def search(
        self,
        query: str,
        *,
        max_results: int = 10,
        language: str | None = None,
    ) -> SearchResults:
        """Execute a search via SearXNG.

        Args:
            query: Search query string.
            max_results: Maximum number of results to return.
            language: Optional language code.

        Returns:
            SearchResults with matched results.

        Raises:
            ProviderError: If the request fails or SearXNG returns an error.
        """
        params: dict[str, Any] = {
            "q": query,
            "format": "json",
            "engines": ",".join(self.engines),
        }

        if language:
            params["language"] = language

        try:
            async with httpx.AsyncClient() as client:
                resp = await client.get(
                    f"{self.searxng_url}/search",
                    params=params,
                    timeout=self.timeout,
                )
                resp.raise_for_status()
                data = resp.json()

        except httpx.TimeoutException as e:
            raise ProviderError(
                provider=self.name,
                message="SearXNG request timed out",
                details=str(e),
            ) from e

        except httpx.HTTPStatusError as e:
            raise ProviderError(
                provider=self.name,
                message=f"SearXNG returned error status {e.response.status_code}",
                details=str(e),
            ) from e

        except httpx.RequestError as e:
            raise ProviderError(
                provider=self.name,
                message="Failed to connect to SearXNG",
                details=str(e),
            ) from e

        except Exception as e:
            raise ProviderError(
                provider=self.name,
                message="Unexpected error during SearXNG search",
                details=str(e),
            ) from e

        # Parse results from SearXNG JSON response
        if not isinstance(data, dict):
            logger.warning("SearXNG response is not a dictionary")
            raw_results = []
        elif "results" not in data:
            logger.warning("SearXNG response missing 'results' key")
            raw_results = []
        else:
            raw_results = data["results"]

        if not isinstance(raw_results, list):
            logger.warning("SearXNG 'results' field is not a list")
            raw_results = []

        results = [
            SearchResult(
                url=r.get("url", "") if isinstance(r, dict) else "",
                title=r.get("title", "") if isinstance(r, dict) else "",
                snippet=r.get("content", "") if isinstance(r, dict) else "",
            )
            for r in raw_results[:max_results]
        ]

        return SearchResults(
            results=results,
            query=query,
            provider=self.name,
        )
