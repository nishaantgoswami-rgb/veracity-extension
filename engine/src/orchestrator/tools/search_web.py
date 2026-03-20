"""SearXNG web search tool.

This tool is a thin wrapper around the search abstraction layer.
"""
from pydantic import BaseModel, Field

from ...search import SearXNGProvider
from .base import BaseTool


class SearchWebInput(BaseModel):
    query: str = Field(description="Search query string")
    max_results: int = Field(default=10, description="Maximum number of results to return")


class SearchResult(BaseModel):
    url: str
    title: str
    snippet: str


class SearchWebOutput(BaseModel):
    results: list[SearchResult]
    query: str  # echo back the query used


class SearchWebTool(BaseTool):
    """Search the web via SearXNG.

    Delegates to the search abstraction layer for the actual HTTP logic.
    """

    name = "search_web"
    description = (
        "Search the web via SearXNG. Returns URLs, titles, and snippets. "
        "Use for finding sources on a topic."
    )

    def __init__(
        self,
        searxng_url: str | None = None,
        language: str | None = None,
    ) -> None:
        """Initialize the search tool.

        Args:
            searxng_url: Optional SearXNG URL override.
            language: Optional language code for search results.
        """
        self.searxng_url = searxng_url
        self.language = language
        self._provider: SearXNGProvider | None = None

    def _get_provider(self) -> SearXNGProvider:
        """Get or create the underlying provider instance."""
        if self._provider is None:
            self._provider = SearXNGProvider(searxng_url=self.searxng_url)
        return self._provider

    async def execute(self, input: SearchWebInput) -> SearchWebOutput:
        """Execute the search tool.

        Args:
            input: Search input with query and max_results.

        Returns:
            Search output with results and query echo.
        """
        provider = self._get_provider()
        search_results = await provider.search(
            query=input.query,
            max_results=input.max_results,
            language=self.language,
        )

        # Map from SearchResults to SearchWebOutput
        return SearchWebOutput(
            results=[
                SearchResult(
                    url=r.url,
                    title=r.title,
                    snippet=r.snippet,
                )
                for r in search_results.results
            ],
            query=input.query,
        )

    def input_schema(self) -> dict:
        return SearchWebInput.model_json_schema()
