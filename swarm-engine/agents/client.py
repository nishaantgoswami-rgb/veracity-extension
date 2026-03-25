"""Anthropic-compatible API client for MiniMax and other providers."""

import os
from typing import Generator, Optional

import anthropic

# Defaults — overridden by env vars
_DEFAULT_BASE_URL = "https://api.minimax.io/anthropic"
_DEFAULT_MODEL = "MiniMax-M2.7-highspeed"
_DEFAULT_MAX_TOKENS = 16000

# MiniMax-specific rate-limit error codes
_RATE_LIMIT_CODES = {2056, 2062}


class RateLimitError(Exception):
    """Raised when the provider returns a rate-limit response."""
    pass


class MiniMaxClient:
    """Anthropic-compatible client. Supports MiniMax and any provider with the same API.

    Configuration via env vars:
        MINIMAX_API_KEY      — API key (required)
        MINIMAX_BASE_URL     — API endpoint (default: https://api.minimax.io/anthropic)
    """

    def __init__(self, model: str | None = None, max_tokens: int = _DEFAULT_MAX_TOKENS):
        api_key = os.environ.get("MINIMAX_API_KEY")
        if not api_key:
            raise EnvironmentError("MINIMAX_API_KEY is not set")

        base_url = os.environ.get("MINIMAX_BASE_URL", _DEFAULT_BASE_URL)

        self._client = anthropic.Anthropic(
            api_key=api_key,
            base_url=base_url,
        )
        self.model = model or os.environ.get("MINIMAX_MODEL", _DEFAULT_MODEL)
        self.max_tokens = max_tokens

        self._input_tokens = 0
        self._output_tokens = 0
        self._calls = 0

    # ------------------------------------------------------------------
    # Public API
    # ------------------------------------------------------------------

    def send(
        self,
        messages: list,
        system: Optional[str] = None,
        tools: Optional[list] = None,
    ) -> anthropic.types.Message:
        """Non-streaming call. Returns the full Message object."""
        kwargs = self._base_kwargs(system, tools)
        try:
            response = self._client.messages.create(messages=messages, **kwargs)
        except anthropic.RateLimitError as exc:
            raise RateLimitError(str(exc)) from exc
        except anthropic.APIStatusError as exc:
            self._check_rate_limit_code(exc)
            raise

        self._track(response.usage)
        return response

    def send_stream(
        self,
        messages: list,
        system: Optional[str] = None,
        tools: Optional[list] = None,
    ) -> Generator:
        """Streaming call. Yields raw stream events for live output."""
        kwargs = self._base_kwargs(system, tools)
        try:
            with self._client.messages.stream(messages=messages, **kwargs) as stream:
                for event in stream:
                    yield event
                final = stream.get_final_message()
        except anthropic.RateLimitError as exc:
            raise RateLimitError(str(exc)) from exc
        except anthropic.APIStatusError as exc:
            self._check_rate_limit_code(exc)
            raise

        self._track(final.usage)

    # ------------------------------------------------------------------
    # Token tracking
    # ------------------------------------------------------------------

    @property
    def total_input_tokens(self) -> int:
        return self._input_tokens

    @property
    def total_output_tokens(self) -> int:
        return self._output_tokens

    def usage_summary(self) -> dict:
        return {
            "input_tokens": self._input_tokens,
            "output_tokens": self._output_tokens,
            "total_tokens": self._input_tokens + self._output_tokens,
            "calls": self._calls,
        }

    # ------------------------------------------------------------------
    # Helpers
    # ------------------------------------------------------------------

    def _base_kwargs(self, system, tools) -> dict:
        kwargs: dict = {"model": self.model, "max_tokens": self.max_tokens}
        if system:
            kwargs["system"] = system
        if tools:
            kwargs["tools"] = tools
        return kwargs

    def _track(self, usage) -> None:
        self._input_tokens += getattr(usage, "input_tokens", 0)
        self._output_tokens += getattr(usage, "output_tokens", 0)
        self._calls += 1

    @staticmethod
    def _check_rate_limit_code(exc: anthropic.APIStatusError) -> None:
        """Re-raise as RateLimitError if the error code matches known MiniMax codes."""
        if exc.status_code == 429:
            raise RateLimitError(str(exc)) from exc
        body = getattr(exc, "body", {}) or {}
        code = body.get("error", {}).get("code") if isinstance(body, dict) else None
        if code in _RATE_LIMIT_CODES:
            raise RateLimitError(str(exc)) from exc
