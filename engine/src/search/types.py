"""Search result types and error models for the search provider abstraction."""
from pydantic import BaseModel, Field


class SearchResult(BaseModel):
    """A single search result with URL, title, and snippet."""

    url: str = Field(description="URL of the search result")
    title: str = Field(description="Title of the search result")
    snippet: str = Field(description="Snippet/description of the search result")


class SearchResults(BaseModel):
    """Container for search results with metadata.

    Matches the shape of SearchWebOutput for seamless migration.
    """

    results: list[SearchResult] = Field(
        default_factory=list,
        description="List of search results",
    )
    query: str = Field(
        description="Query echo - the search query that produced these results"
    )
    provider_name: str = Field(
        description="Name of the search provider that produced these results"
    )


class ProviderError(Exception):
    """Base exception for search provider errors."""

    def __init__(self, message: str, provider: str | None = None):
        self.message = message
        self.provider = provider
        super().__init__(message)

    def __reduce__(self) -> tuple[type, tuple[str, str | None]]:
        return (self.__class__, (self.message, self.provider))


class RateLimited(ProviderError):
    """Raised when the search provider returns a 429 response."""

    def __init__(self, message: str = "Rate limit exceeded", provider: str | None = None):
        super().__init__(message, provider)


class AuthFailed(ProviderError):
    """Raised when authentication with the search provider fails."""

    def __init__(self, message: str = "Authentication failed", provider: str | None = None):
        super().__init__(message, provider)


class Unavailable(ProviderError):
    """Raised when the search provider is unavailable or returns an unexpected error."""

    def __init__(self, message: str = "Search provider unavailable", provider: str | None = None):
        super().__init__(message, provider)
