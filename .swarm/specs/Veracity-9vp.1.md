# Tool Registry: Define Tool Interface with Pydantic Input/Output Models

## Bead: Veracity-9vp.1

## Goal
Define the abstract tool interface and implement Pydantic input/output models for all orchestrator tools. Each tool is a callable with typed inputs and outputs. The tool registry maps tool names to implementations and provides OpenAI function-calling compatible schemas.

## Files to Create
- `engine/src/orchestrator/__init__.py` — update with exports
- `engine/src/orchestrator/tools/__init__.py` — tool registry init
- `engine/src/orchestrator/tools/base.py` — abstract BaseTool class
- `engine/src/orchestrator/tools/search_web.py` — SearXNG search tool
- `engine/src/orchestrator/tools/scrape_url.py` — URL scraping tool
- `engine/src/orchestrator/tools/knowledge.py` — add_to_knowledge + search_knowledge tools
- `engine/src/orchestrator/tools/extract_claims.py` — claim extraction tool
- `engine/src/orchestrator/tools/registry.py` — tool registry

## Requirements

### 1. Base Tool Interface (`engine/src/orchestrator/tools/base.py`)

```python
"""Abstract base class for orchestrator tools."""
from abc import ABC, abstractmethod
from typing import Any, TypeVar

from pydantic import BaseModel

InputT = TypeVar("InputT", bound=BaseModel)
OutputT = TypeVar("OutputT", bound=BaseModel)


class BaseTool(ABC):
    """Abstract tool that the orchestrator can dispatch."""

    name: str  # unique tool name for registry lookup
    description: str  # natural language description for LLM

    @abstractmethod
    async def execute(self, input: BaseModel) -> BaseModel:
        """Execute the tool with typed input, return typed output."""
        ...

    def to_openai_function(self) -> dict:
        """Convert to OpenAI function-calling schema for LLM tool use."""
        return {
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.input_schema(),
            },
        }

    @abstractmethod
    def input_schema(self) -> dict:
        """Return JSON Schema for the tool's input model."""
        ...
```

### 2. Search Web Tool (`engine/src/orchestrator/tools/search_web.py`)

```python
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

    def __init__(self, searxng_url: str = "http://searxng:8080"):
        self.searxng_url = searxng_url

    async def execute(self, input: SearchWebInput) -> SearchWebOutput:
        import httpx

        async with httpx.AsyncClient() as client:
            resp = await client.get(
                f"{self.searxng_url}/search",
                params={
                    "q": input.query,
                    "format": "json",
                    "engines": "google,bing,duckduckgo",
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
            for r in data.get("results", [])[:input.max_results]
        ]

        return SearchWebOutput(results=results, query=input.query)

    def input_schema(self) -> dict:
        return SearchWebInput.model_json_schema()
```

### 3. Scrape URL Tool (`engine/src/orchestrator/tools/scrape_url.py`)

```python
"""Full article scraping tool."""
from pydantic import BaseModel, Field
from .base import BaseTool


class ScrapeUrlInput(BaseModel):
    url: str = Field(description="URL to scrape")


class ScrapeUrlOutput(BaseModel):
    url: str
    title: str
    text: str  # full article text
    author: str | None = None
    published_date: str | None = None
    success: bool = True
    error: str | None = None


class ScrapeUrlTool(BaseTool):
    name = "scrape_url"
    description = (
        "Scrape the full text content from a URL. Returns the article title, "
        "full text, author, and publication date. Use after search_web to get "
        "complete article content."
    )

    async def execute(self, input: ScrapeUrlInput) -> ScrapeUrlOutput:
        import httpx
        from html.parser import HTMLParser
        # Use a simple extraction approach; can be enhanced with readability/trafilatura

        try:
            async with httpx.AsyncClient(follow_redirects=True) as client:
                resp = await client.get(input.url, timeout=30.0)
                resp.raise_for_status()
                html = resp.text

            # Basic text extraction (placeholder — real implementation should use
            # trafilatura or readability-lxml for production quality)
            import re
            # Strip HTML tags
            text = re.sub(r'<script[^>]*>.*?</script>', '', html, flags=re.DOTALL)
            text = re.sub(r'<style[^>]*>.*?</style>', '', text, flags=re.DOTALL)
            text = re.sub(r'<[^>]+>', ' ', text)
            text = re.sub(r'\s+', ' ', text).strip()

            # Extract title
            title_match = re.search(r'<title[^>]*>(.*?)</title>', html, re.DOTALL)
            title = title_match.group(1).strip() if title_match else input.url

            return ScrapeUrlOutput(url=input.url, title=title, text=text[:50000])
        except Exception as e:
            return ScrapeUrlOutput(
                url=input.url, title="", text="", success=False, error=str(e)
            )

    def input_schema(self) -> dict:
        return ScrapeUrlInput.model_json_schema()
```

### 4. Knowledge Tools (`engine/src/orchestrator/tools/knowledge.py`)

```python
"""Cognee knowledge store tools (add + search)."""
from pydantic import BaseModel, Field
from .base import BaseTool


class AddToKnowledgeInput(BaseModel):
    content: str = Field(description="Text content to add to the knowledge graph")
    source_url: str = Field(default="", description="Source URL for provenance")
    dataset: str = Field(default="default", description="Dataset name for scoping")


class AddToKnowledgeOutput(BaseModel):
    success: bool
    message: str


class AddToKnowledgeTool(BaseTool):
    name = "add_to_knowledge"
    description = (
        "Add content to the knowledge graph via Cognee. The content will be "
        "automatically processed to extract entities and relationships. "
        "Use after scraping articles to build the knowledge base."
    )

    async def execute(self, input: AddToKnowledgeInput) -> AddToKnowledgeOutput:
        from ..knowledge.engine import add_content, cognify

        try:
            await add_content(input.content, dataset_name=input.dataset)
            await cognify(dataset_name=input.dataset)
            return AddToKnowledgeOutput(
                success=True,
                message=f"Content added and cognified in dataset '{input.dataset}'",
            )
        except Exception as e:
            return AddToKnowledgeOutput(success=False, message=str(e))

    def input_schema(self) -> dict:
        return AddToKnowledgeInput.model_json_schema()


class SearchKnowledgeInput(BaseModel):
    query: str = Field(description="Search query for the knowledge graph")
    dataset: str = Field(default="default", description="Dataset to search in")


class SearchKnowledgeOutput(BaseModel):
    results: list[dict]  # Cognee search results (structure varies)
    query: str


class SearchKnowledgeTool(BaseTool):
    name = "search_knowledge"
    description = (
        "Search the knowledge graph using hybrid graph+vector search. "
        "Returns relevant entities, relationships, and text chunks. "
        "Use to find connections and cross-reference information."
    )

    async def execute(self, input: SearchKnowledgeInput) -> SearchKnowledgeOutput:
        from ..knowledge.engine import search_knowledge

        results = await search_knowledge(input.query, dataset_name=input.dataset)
        # Convert Cognee results to dicts for serialization
        serialized = [
            r.model_dump() if hasattr(r, "model_dump") else dict(r)
            for r in results
        ]
        return SearchKnowledgeOutput(results=serialized, query=input.query)

    def input_schema(self) -> dict:
        return SearchKnowledgeInput.model_json_schema()
```

### 5. Extract Claims Tool (`engine/src/orchestrator/tools/extract_claims.py`)

```python
"""LLM-powered claim extraction tool."""
from pydantic import BaseModel, Field
from .base import BaseTool


class ExtractClaimsInput(BaseModel):
    text: str = Field(description="Text to extract claims from")
    source_url: str = Field(default="", description="Source URL for attribution")


class ExtractedClaim(BaseModel):
    text: str  # the claim statement
    attribution: str = ""  # who made the claim
    confidence: float = 0.5  # extraction confidence
    is_opinion: bool = False


class ExtractClaimsOutput(BaseModel):
    claims: list[ExtractedClaim]
    source_url: str


class ExtractClaimsTool(BaseTool):
    name = "extract_claims"
    description = (
        "Extract factual claims and assertions from text using LLM analysis. "
        "Each claim is tagged with its attribution and whether it's a factual "
        "assertion or opinion. Use on scraped article text."
    )

    async def execute(self, input: ExtractClaimsInput) -> ExtractClaimsOutput:
        # Placeholder — actual LLM call implemented when orchestrator core is built
        # This tool will use litellm to call the configured LLM
        return ExtractClaimsOutput(claims=[], source_url=input.source_url)

    def input_schema(self) -> dict:
        return ExtractClaimsInput.model_json_schema()
```

### 6. Tool Registry (`engine/src/orchestrator/tools/registry.py`)

```python
"""Tool registry: maps tool names to implementations."""
from .base import BaseTool
from .search_web import SearchWebTool
from .scrape_url import ScrapeUrlTool
from .knowledge import AddToKnowledgeTool, SearchKnowledgeTool
from .extract_claims import ExtractClaimsTool


class ToolRegistry:
    """Registry of all available tools for the orchestrator."""

    def __init__(self):
        self._tools: dict[str, BaseTool] = {}

    def register(self, tool: BaseTool) -> None:
        """Register a tool by its name."""
        self._tools[tool.name] = tool

    def get(self, name: str) -> BaseTool | None:
        """Get a tool by name."""
        return self._tools.get(name)

    def all_tools(self) -> list[BaseTool]:
        """Return all registered tools."""
        return list(self._tools.values())

    def to_openai_functions(self) -> list[dict]:
        """Convert all tools to OpenAI function-calling schemas."""
        return [tool.to_openai_function() for tool in self._tools.values()]

    def tool_names(self) -> list[str]:
        """Return names of all registered tools."""
        return list(self._tools.keys())


def create_default_registry(searxng_url: str = "http://searxng:8080") -> ToolRegistry:
    """Create a registry with all default tools."""
    registry = ToolRegistry()
    registry.register(SearchWebTool(searxng_url=searxng_url))
    registry.register(ScrapeUrlTool())
    registry.register(AddToKnowledgeTool())
    registry.register(SearchKnowledgeTool())
    registry.register(ExtractClaimsTool())
    return registry
```

### 7. Package Init (`engine/src/orchestrator/tools/__init__.py`)

```python
from .base import BaseTool
from .registry import ToolRegistry, create_default_registry
from .search_web import SearchWebTool, SearchWebInput, SearchWebOutput
from .scrape_url import ScrapeUrlTool, ScrapeUrlInput, ScrapeUrlOutput
from .knowledge import (
    AddToKnowledgeTool, AddToKnowledgeInput, AddToKnowledgeOutput,
    SearchKnowledgeTool, SearchKnowledgeInput, SearchKnowledgeOutput,
)
from .extract_claims import ExtractClaimsTool, ExtractClaimsInput, ExtractClaimsOutput

__all__ = [
    "BaseTool", "ToolRegistry", "create_default_registry",
    "SearchWebTool", "SearchWebInput", "SearchWebOutput",
    "ScrapeUrlTool", "ScrapeUrlInput", "ScrapeUrlOutput",
    "AddToKnowledgeTool", "AddToKnowledgeInput", "AddToKnowledgeOutput",
    "SearchKnowledgeTool", "SearchKnowledgeInput", "SearchKnowledgeOutput",
    "ExtractClaimsTool", "ExtractClaimsInput", "ExtractClaimsOutput",
]
```

## Acceptance Criteria
- [ ] `BaseTool` abstract class defined with `execute()`, `to_openai_function()`, `input_schema()`
- [ ] 5 tool classes implemented: SearchWeb, ScrapeUrl, AddToKnowledge, SearchKnowledge, ExtractClaims
- [ ] Each tool has typed Pydantic Input and Output models
- [ ] `ToolRegistry` can register, look up, and list tools
- [ ] `create_default_registry()` returns a registry with all 5 tools
- [ ] `to_openai_functions()` returns valid function-calling schemas
- [ ] All imports resolve (no circular dependencies)
- [ ] `ruff check engine/src/orchestrator/` passes

## Reference
See `docs/0014-investigation-engine-cognee.md` section 2 for the tool list.
