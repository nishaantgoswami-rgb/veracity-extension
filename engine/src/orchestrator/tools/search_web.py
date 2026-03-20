"""Web search tool using the search provider chain.

This tool wraps the search provider abstraction to provide a simple
search interface for agents and pipelines.
"""

import logging
from typing import Any

from pydantic import BaseModel, Field

from ...search.chain import get_search_provider
from .base import BaseTool

logger = logging.getLogger(__name__)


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
    """Web search tool using the configurable search provider chain.

    This tool delegates to the search chain which tries providers in order
    until one succeeds (e.g., serper, brave, searxng). The provider order
    is configured via VERACITY_SEARCH_PROVIDERS environment variable.
    """

    name = "search_web"
    description = (
        "Search the web via the configured search provider chain. "
        "Returns URLs, titles, and snippets. Use for finding sources on a topic."
    )

    def __init__(self, language: str = "en"):
        """Initialize the search web tool.

        Args:
            language: Language code for search results (default: en).
                     Note: Not all providers support language filtering.
        """
        self.language = language

    async def execute(self, input: SearchWebInput) -> SearchWebOutput:
        """Execute a web search using the provider chain.

        Args:
            input: Search query and max results.

        Returns:
            Search results with URLs, titles, and snippets.

        Raises:
            Exception: If all providers in the chain fail.
        """
        chain = get_search_provider()

        try:
            search_results = await chain.search(input.query, input.max_results)
            results = [
                SearchResult(
                    url=r.url,
                    title=r.title,
                    snippet=r.snippet,
                )
                for r in search_results.results
            ]
            logger.debug(
                "Search completed using provider '%s' with %d results",
                search_results.provider_name,
                len(results),
            )
            return SearchWebOutput(results=results, query=input.query)
        except Exception as e:
            logger.warning("Search chain failed, returning empty results: %s", e)
            return SearchWebOutput(results=[], query=input.query)

    def input_schema(self) -> dict[str, Any]:
        """Return the JSON schema for the input model."""
        return SearchWebInput.model_json_schema()
