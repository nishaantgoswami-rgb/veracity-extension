"""LLM client with direct provider routing.

Supports multiple providers via OpenAI-compatible endpoints:
  - gemini/model-name  → Google Gemini (OpenAI-compatible)
  - minimax/model-name → MiniMax (OpenAI-compatible)
  - openai/model-name  → OpenAI
  - anthropic/model-name → Anthropic (native SDK)

Model names use the provider/model format. The provider prefix
determines which client and endpoint to use.
"""
import json
import logging
import os
from dataclasses import dataclass, field

import anthropic
import openai

logger = logging.getLogger(__name__)

# ── Provider routing ──

_OPENAI_COMPAT_PROVIDERS: dict[str, dict] = {
    "gemini": {
        "base_url": "https://generativelanguage.googleapis.com/v1beta/openai/",
        "api_key_env": "GEMINI_API_KEY",
    },
    "openai": {
        "base_url": "https://api.openai.com/v1",
        "api_key_env": "OPENAI_API_KEY",
    },
    "groq": {
        "base_url": "https://api.groq.com/openai/v1",
        "api_key_env": "GROQ_API_KEY",
    },
    "deepseek": {
        "base_url": "https://api.deepseek.com/v1",
        "api_key_env": "DEEPSEEK_API_KEY",
    },
}

# Anthropic-compatible providers (use Anthropic SDK with custom base_url)
_ANTHROPIC_COMPAT_PROVIDERS: dict[str, dict] = {
    "anthropic": {
        "base_url": None,  # default Anthropic endpoint
        "api_key_env": "ANTHROPIC_API_KEY",
    },
    "minimax": {
        "base_url": "https://api.minimax.io/anthropic",
        "api_key_env": "MINIMAX_API_KEY",
    },
}

# Singleton clients per provider
_openai_clients: dict[str, openai.AsyncOpenAI] = {}
_anthropic_clients: dict[str, anthropic.AsyncAnthropic] = {}


def _parse_model(model: str) -> tuple[str, str]:
    """Parse 'provider/model-name' into (provider, model_name)."""
    if "/" in model:
        provider, model_name = model.split("/", 1)
        return provider.lower(), model_name
    # No prefix — guess from model name
    lower = model.lower()
    if lower.startswith("gemini"):
        return "gemini", model
    if lower.startswith("minimax"):
        return "minimax", model
    if lower.startswith("claude"):
        return "anthropic", model
    return "openai", model


def _get_openai_client(provider: str) -> openai.AsyncOpenAI:
    """Get or create an OpenAI-compatible client for the given provider."""
    if provider not in _openai_clients:
        config = _OPENAI_COMPAT_PROVIDERS.get(provider)
        if not config:
            raise ValueError(f"Unknown provider: {provider}")
        api_key = os.environ.get(config["api_key_env"], "")
        if not api_key:
            raise ValueError(
                f"{config['api_key_env']} environment variable is required for {provider}"
            )
        _openai_clients[provider] = openai.AsyncOpenAI(
            api_key=api_key,
            base_url=config["base_url"],
        )
    return _openai_clients[provider]


def _get_anthropic_client(provider: str = "anthropic") -> anthropic.AsyncAnthropic:
    """Get or create an Anthropic-compatible client for the given provider."""
    if provider not in _anthropic_clients:
        config = _ANTHROPIC_COMPAT_PROVIDERS.get(provider)
        if not config:
            raise ValueError(f"Unknown Anthropic-compatible provider: {provider}")
        api_key = os.environ.get(config["api_key_env"], "")
        if not api_key:
            raise ValueError(
                f"{config['api_key_env']} environment variable is required for {provider}"
            )
        kwargs: dict = {"api_key": api_key}
        if config["base_url"]:
            kwargs["base_url"] = config["base_url"]
        _anthropic_clients[provider] = anthropic.AsyncAnthropic(**kwargs)
    return _anthropic_clients[provider]


# ── Response wrappers ──


@dataclass
class ToolCallFunction:
    name: str
    arguments: str


@dataclass
class ToolCall:
    id: str
    function: ToolCallFunction


@dataclass
class ResponseMessage:
    content: str | None = None
    tool_calls: list[ToolCall] | None = None

    def model_dump(self) -> dict:
        """Serialize to dict matching the format expected by message history."""
        result: dict = {"role": "assistant"}
        blocks: list[dict] = []
        if self.content:
            blocks.append({"type": "text", "text": self.content})
        if self.tool_calls:
            for tc in self.tool_calls:
                blocks.append({
                    "type": "tool_use",
                    "id": tc.id,
                    "name": tc.function.name,
                    "input": json.loads(tc.function.arguments),
                })
        result["content"] = blocks
        return result


@dataclass
class ResponseChoice:
    message: ResponseMessage


@dataclass
class LLMResponse:
    """Wrapper matching the structure callers expect."""
    choices: list[ResponseChoice] = field(default_factory=list)


# ── Streaming wrappers ──


@dataclass
class StreamDelta:
    """A single chunk from a streaming response."""
    content: str | None = None


@dataclass
class StreamChoice:
    delta: StreamDelta


@dataclass
class StreamChunk:
    choices: list[StreamChoice]


# ── OpenAI-compatible path ──


async def _acomplete_openai(
    provider: str,
    model_name: str,
    messages: list[dict],
    **kwargs,
) -> LLMResponse:
    """Call an OpenAI-compatible endpoint."""
    client = _get_openai_client(provider)

    call_kwargs: dict = {
        "model": model_name,
        "messages": messages,
        "max_tokens": kwargs.get("max_tokens", 4096),
    }
    if kwargs.get("tools"):
        call_kwargs["tools"] = kwargs["tools"]
    if kwargs.get("tool_choice") is not None:
        call_kwargs["tool_choice"] = kwargs["tool_choice"]
    if kwargs.get("temperature") is not None:
        call_kwargs["temperature"] = kwargs["temperature"]
    if kwargs.get("response_format") is not None:
        call_kwargs["response_format"] = kwargs["response_format"]

    response = await client.chat.completions.create(**call_kwargs)
    return _wrap_openai_response(response)


def _wrap_openai_response(response) -> LLMResponse:
    """Convert OpenAI SDK response to our wrapper format."""
    choice = response.choices[0]
    msg = choice.message

    tool_calls_out: list[ToolCall] | None = None
    if msg.tool_calls:
        tool_calls_out = [
            ToolCall(
                id=tc.id,
                function=ToolCallFunction(
                    name=tc.function.name,
                    arguments=tc.function.arguments,
                ),
            )
            for tc in msg.tool_calls
        ]

    return LLMResponse(
        choices=[ResponseChoice(
            message=ResponseMessage(
                content=msg.content,
                tool_calls=tool_calls_out,
            )
        )]
    )


# ── Anthropic path ──


def _convert_tools_to_anthropic(tools: list[dict] | None) -> list[dict] | None:
    """Convert OpenAI-format tool definitions to Anthropic format."""
    if not tools:
        return None
    converted = []
    for tool in tools:
        fn = tool.get("function", tool)
        converted.append({
            "name": fn["name"],
            "description": fn.get("description", ""),
            "input_schema": fn.get("parameters", {"type": "object", "properties": {}}),
        })
    return converted


def _convert_messages_for_anthropic(messages: list[dict]) -> tuple[str | None, list[dict]]:
    """Extract system prompt and convert messages to Anthropic format."""
    system_parts: list[str] = []
    anthropic_messages: list[dict] = []

    for msg in messages:
        role = msg.get("role", "")

        if role == "system":
            system_parts.append(msg["content"])

        elif role == "assistant":
            content = msg.get("content")
            if isinstance(content, list):
                anthropic_messages.append({"role": "assistant", "content": content})
            elif isinstance(content, str):
                anthropic_messages.append({"role": "assistant", "content": content})
            else:
                blocks: list[dict] = []
                if content:
                    blocks.append({"type": "text", "text": content})
                tool_calls = msg.get("tool_calls", [])
                if tool_calls:
                    for tc in tool_calls:
                        fn = tc.get("function", {})
                        args = fn.get("arguments", "{}")
                        if isinstance(args, str):
                            try:
                                args = json.loads(args)
                            except json.JSONDecodeError:
                                args = {}
                        blocks.append({
                            "type": "tool_use",
                            "id": tc.get("id", ""),
                            "name": fn.get("name", ""),
                            "input": args,
                        })
                if blocks:
                    anthropic_messages.append({"role": "assistant", "content": blocks})

        elif role == "tool":
            tool_call_id = msg.get("tool_call_id", "")
            tool_content = msg.get("content", "")
            if (
                anthropic_messages
                and anthropic_messages[-1]["role"] == "user"
                and isinstance(anthropic_messages[-1]["content"], list)
                and any(
                    b.get("type") == "tool_result"
                    for b in anthropic_messages[-1]["content"]
                )
            ):
                anthropic_messages[-1]["content"].append({
                    "type": "tool_result",
                    "tool_use_id": tool_call_id,
                    "content": tool_content,
                })
            else:
                anthropic_messages.append({
                    "role": "user",
                    "content": [{
                        "type": "tool_result",
                        "tool_use_id": tool_call_id,
                        "content": tool_content,
                    }],
                })

        elif role == "user":
            anthropic_messages.append({"role": "user", "content": msg["content"]})

    system = "\n\n".join(system_parts) if system_parts else None
    return system, anthropic_messages


async def _acomplete_anthropic(
    provider: str,
    model_name: str,
    messages: list[dict],
    **kwargs,
) -> LLMResponse:
    """Call an Anthropic-compatible API (Anthropic, MiniMax)."""
    client = _get_anthropic_client(provider)

    system, converted_messages = _convert_messages_for_anthropic(messages)
    anthropic_tools = _convert_tools_to_anthropic(kwargs.get("tools"))

    call_kwargs: dict = {
        "model": model_name,
        "messages": converted_messages,
        "max_tokens": kwargs.get("max_tokens", 4096),
    }
    if system:
        call_kwargs["system"] = system
    if anthropic_tools:
        call_kwargs["tools"] = anthropic_tools
    tc = kwargs.get("tool_choice")
    if tc is not None:
        if tc == "none":
            call_kwargs.pop("tools", None)
        elif tc == "auto":
            call_kwargs["tool_choice"] = {"type": "auto"}
        elif isinstance(tc, dict):
            call_kwargs["tool_choice"] = tc
    if kwargs.get("temperature") is not None:
        call_kwargs["temperature"] = kwargs["temperature"]

    response = await client.messages.create(**call_kwargs)
    return _wrap_anthropic_response(response)


def _wrap_anthropic_response(response) -> LLMResponse:
    """Convert Anthropic response to our wrapper format."""
    text_parts: list[str] = []
    tool_calls: list[ToolCall] = []

    for block in response.content:
        if block.type == "text":
            text_parts.append(block.text)
        elif block.type == "tool_use":
            tool_calls.append(ToolCall(
                id=block.id,
                function=ToolCallFunction(
                    name=block.name,
                    arguments=json.dumps(block.input),
                ),
            ))

    content = "\n".join(text_parts) if text_parts else None
    return LLMResponse(
        choices=[ResponseChoice(
            message=ResponseMessage(
                content=content,
                tool_calls=tool_calls if tool_calls else None,
            )
        )]
    )


# ── Streaming (OpenAI-compatible only) ──


class AsyncStreamIterator:
    """Async iterator wrapping OpenAI-compatible streaming."""

    def __init__(self, provider: str, model_name: str, kwargs: dict):
        self._provider = provider
        self._model_name = model_name
        self._kwargs = kwargs

    def __aiter__(self):
        return self._iterate()

    async def _iterate(self):
        client = _get_openai_client(self._provider)
        call_kwargs = {
            "model": self._model_name,
            "messages": self._kwargs["messages"],
            "max_tokens": self._kwargs.get("max_tokens", 4096),
            "stream": True,
        }
        if self._kwargs.get("tools"):
            call_kwargs["tools"] = self._kwargs["tools"]
        if self._kwargs.get("temperature") is not None:
            call_kwargs["temperature"] = self._kwargs["temperature"]

        response = await client.chat.completions.create(**call_kwargs)
        async for chunk in response:
            if chunk.choices and chunk.choices[0].delta.content:
                yield StreamChunk(
                    choices=[StreamChoice(
                        delta=StreamDelta(content=chunk.choices[0].delta.content)
                    )]
                )


# ── Main API ──


async def acomplete(
    model: str,
    messages: list[dict],
    *,
    system: str | None = None,
    max_tokens: int = 4096,
    stream: bool = False,
    tools: list[dict] | None = None,
    tool_choice: str | dict | None = None,
    temperature: float | None = None,
    response_format: dict | None = None,
    extra_body: dict | None = None,
    thinking: dict | None = None,
) -> "LLMResponse | AsyncStreamIterator":
    """Call the LLM, routing to the correct provider.

    Model names use provider/model format:
      - gemini/gemini-2.0-flash
      - minimax/MiniMax-M2.7-highspeed
      - anthropic/claude-sonnet-4-20250514
      - openai/gpt-4o
    """
    provider, model_name = _parse_model(model)

    # Prepend system message for OpenAI-compatible providers
    if system:
        messages = [{"role": "system", "content": system}] + messages

    kwargs = dict(
        max_tokens=max_tokens,
        tools=tools,
        tool_choice=tool_choice,
        temperature=temperature,
        response_format=response_format,
    )

    is_anthropic_compat = provider in _ANTHROPIC_COMPAT_PROVIDERS

    if stream and not is_anthropic_compat:
        return AsyncStreamIterator(provider, model_name, {"messages": messages, **kwargs})

    if is_anthropic_compat:
        return await _acomplete_anthropic(provider, model_name, messages, **kwargs)
    else:
        return await _acomplete_openai(provider, model_name, messages, **kwargs)
