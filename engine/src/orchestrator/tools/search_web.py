"""SearXNG web search tool."""

from pydantic import BaseModel, Field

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
    name = "search_web"
    description = (
        "Search the web via SearXNG. Returns URLs, titles, and snippets. "
        "Use for finding sources on a topic."
    )

    def __init__(self, searxng_url: str = "http://searxng:8080", language: str = "en"):
        self.searxng_url = searxng_url
        self.language = language

    async def execute(self, input: SearchWebInput) -> SearchWebOutput:
        import httpx

        async with httpx.AsyncClient() as client:
            resp = await client.get(
                f"{self.searxng_url}/search",
                params={
                    "q": input.query,
                    "format": "json",
                    "language": self.language,
                    "engines": "google,duckduckgo,brave",
                },
                timeout=30.0,
            )
            resp.raise_for_status()
            data = resp.json()

        results = [
            SearchResult(
                url=r.get("url", ""),
                title=r.get("title", ""),
                snippet=r.get("content", ""),
            )
            for r in data.get("results", [])[: input.max_results]
        ]

        return SearchWebOutput(results=results, query=input.query)

    def input_schema(self) -> dict:
        return SearchWebInput.model_json_schema()
