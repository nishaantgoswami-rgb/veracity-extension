"""SearXNG web search tool.

This tool wraps the SearXNGProvider to provide a backward-compatible interface
for existing code that uses SearchWebTool. New code should use SearXNGProvider
directly.
"""
from pydantic import BaseModel, Field

from src.search import SearXNGProvider

from .base import BaseTool


class SearchWebInput(BaseModel):
    """Input schema for the SearchWebTool."""

    query: str = Field(description="Search query string")
    max_results: int = Field(default=10, description="Maximum number of results to return")


class SearchResult(BaseModel):
    """A single search result (kept for backward compatibility)."""

    url: str
    title: str
    snippet: str


class SearchWebOutput(BaseModel):
    """Output schema for the SearchWebTool (kept for backward compatibility)."""

    results: list[SearchResult]
    query: str  # echo back the query used


class SearchWebTool(BaseTool):
    """Search web via SearXNG.

    This is a thin wrapper around SearXNGProvider that implements the
    BaseTool interface for backward compatibility with existing code.
    """

    name = "search_web"
    description = (
        "Search the web via SearXNG. Returns URLs, titles, and snippets. "
        "Use for finding sources on a topic."
    )

    def __init__(self, searxng_url: str = "http://searxng:8080", language: str = "en"):
        """Initialize the SearchWebTool.

        Args:
            searxng_url: URL of the SearXNG instance (default: http://searxng:8080).
            language: Language code for search results (default: en).
        """
        self._provider = SearXNGProvider(url=searxng_url, language=language)

    async def execute(self, input: SearchWebInput) -> SearchWebOutput:
        """Execute a web search.

        Args:
            input: SearchWebInput containing the query and max_results.

        Returns:
            SearchWebOutput containing the search results.
        """
        search_results = await self._provider.search(
            query=input.query,
            max_results=input.max_results,
        )

        # Convert SearchResult to the legacy SearchResult format
        results = [
            SearchResult(
                url=r.url,
                title=r.title,
                snippet=r.snippet,
            )
            for r in search_results.results
        ]

        return SearchWebOutput(results=results, query=search_results.query)

    def input_schema(self) -> dict:
        """Return the input JSON schema for this tool."""
        return SearchWebInput.model_json_schema()
