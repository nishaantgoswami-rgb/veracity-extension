"""Tool registry: maps tool names to implementations."""
from .base import BaseTool
from .extract_claims import ExtractClaimsTool
from .knowledge import AddToKnowledgeTool, SearchKnowledgeTool
from .scrape_url import ScrapeUrlTool
from .search_web import SearchWebTool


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
