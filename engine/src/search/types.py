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


class ProviderError(Exception):
    """Error raised by a search provider.

    Inherits from Exception so it can be raised and caught as an exception.
    Fields are defined as class annotations for documentation purposes.
    """

    provider: str
    message: str
    details: str | None = None

    def __init__(
        self,
        provider: str,
        message: str,
        details: str | None = None,
    ) -> None:
        self.provider = provider
        self.message = message
        self.details = details
        super().__init__(f"{provider}: {message}")

    def __repr__(self) -> str:
        return (
            f"ProviderError("
            f"provider={self.provider!r}, "
            f"message={self.message!r}, "
            f"details={self.details!r})"
        )


class RateLimited(ProviderError):
    """Raised when a provider returns a 429 Too Many Requests response."""

    def __init__(
        self,
        message: str,
        provider: str | None = None,
        details: str | None = None,
    ) -> None:
        super().__init__(provider=provider or "", message=message, details=details)


class AuthFailed(ProviderError):
    """Raised when authentication fails (invalid API key, missing credentials)."""

    def __init__(
        self,
        message: str,
        provider: str | None = None,
        details: str | None = None,
    ) -> None:
        super().__init__(provider=provider or "", message=message, details=details)


class Unavailable(ProviderError):
    """Raised when a provider is unavailable or returns an unexpected error."""

    def __init__(
        self,
        message: str,
        provider: str | None = None,
        details: str | None = None,
    ) -> None:
        super().__init__(provider=provider or "", message=message, details=details)
