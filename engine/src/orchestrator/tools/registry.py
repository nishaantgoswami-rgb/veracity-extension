"""Tool registry: maps tool names to implementations."""
from .base import BaseTool
from .delegate import DelegateInvestigationTool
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


def create_default_registry(
    searxng_url: str = "http://searxng:8080",
    language: str = "en",
    model: str = "",
) -> ToolRegistry:
    """Create a registry with all default tools.

    The base registry (search, scrape, knowledge, claims) is also used as the
    sub-agent tool set.  The delegate tool wraps this base registry so
    sub-agents cannot recursively delegate (no infinite depth).
    """
    # Base tools available to both parent and sub-agents
    base_registry = ToolRegistry()
    base_registry.register(SearchWebTool(searxng_url=searxng_url, language=language))
    base_registry.register(ScrapeUrlTool())
    base_registry.register(AddToKnowledgeTool())
    base_registry.register(SearchKnowledgeTool())
    base_registry.register(ExtractClaimsTool())

    # Full registry adds delegation (parent-only)
    full_registry = ToolRegistry()
    for tool in base_registry.all_tools():
        full_registry.register(tool)

    if model:
        full_registry.register(
            DelegateInvestigationTool(
                model=model,
                sub_registry=base_registry,
                language=language,
            )
        )

    return full_registry
