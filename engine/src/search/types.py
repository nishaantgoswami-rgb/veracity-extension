"""Search result types for the Veracity search abstraction."""
from pydantic import BaseModel, Field


class SearchResult(BaseModel):
    """A single search result from a provider."""

    url: str = Field(description="URL of the result")
    title: str = Field(description="Title of the result")
    snippet: str = Field(description="Snippet/description of the result")


class SearchResults(BaseModel):
    """Container for search results and metadata."""

    results: list[SearchResult] = Field(default_factory=list)
    query: str = Field(description="The query that produced these results")
    provider: str = Field(description="Name of the provider that produced these results")


class ProviderError(Exception, BaseModel):
    """Error raised by a search provider.

    Inherits from both Exception (so it can be raised) and BaseModel
    (so it can be validated by Pydantic).
    """

    provider: str = Field(description="Name of the provider that failed")
    message: str = Field(description="Human-readable error message")
    details: str | None = Field(default=None, description="Additional error details")
