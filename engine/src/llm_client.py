"""Thin LLM client wrapper around the Anthropic SDK.

Supports both Anthropic models (default endpoint) and MiniMax models
(via their Anthropic-compatible API at https://api.minimax.io/anthropic).
"""
import os
import logging
from dataclasses import dataclass, field

import anthropic

logger = logging.getLogger(__name__)

# ── Singleton clients ──

_anthropic_client: anthropic.AsyncAnthropic | None = None
_minimax_client: anthropic.AsyncAnthropic | None = None


def _get_anthropic_client() -> anthropic.AsyncAnthropic:
    global _anthropic_client
    if _anthropic_client is None:
        _anthropic_client = anthropic.AsyncAnthropic(
            api_key=os.environ.get("ANTHROPIC_API_KEY", ""),
        )
    return _anthropic_client


def _get_minimax_client() -> anthropic.AsyncAnthropic:
    global _minimax_client
    if _minimax_client is None:
        _minimax_client = anthropic.AsyncAnthropic(
            api_key=os.environ.get("MINIMAX_API_KEY", ""),
            base_url="https://api.minimax.io/anthropic",
        )
    return _minimax_client


def _client_for_model(model: str) -> anthropic.AsyncAnthropic:
    """Return the appropriate client based on model name."""
    if model.lower().startswith("minimax"):
        return _get_minimax_client()
    return _get_anthropic_client()


# ── Response wrappers ──
# These provide a consistent interface so callers can access response data
# uniformly regardless of provider.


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
                import json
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
    """Wrapper that mimics the structure callers expect from litellm."""
    choices: list[ResponseChoice] = field(default_factory=list)


# ── Tool format conversion ──


def _convert_tools_to_anthropic(tools: list[dict] | None) -> list[dict] | None:
    """Convert OpenAI-format tool definitions to Anthropic format.

    OpenAI format:
        {"type": "function", "function": {"name": ..., "description": ..., "parameters": ...}}

    Anthropic format:
        {"name": ..., "description": ..., "input_schema": ...}
    """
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


# ── Message format conversion ──


def _convert_messages(messages: list[dict]) -> tuple[str | None, list[dict]]:
    """Extract system prompt and convert messages to Anthropic format.

    Returns (system_prompt, anthropic_messages).
    """
    system_parts: list[str] = []
    anthropic_messages: list[dict] = []

    for msg in messages:
        role = msg.get("role", "")

        if role == "system":
            system_parts.append(msg["content"])

        elif role == "assistant":
            # Could be a plain text message or one with tool_use blocks
            content = msg.get("content")
            if isinstance(content, list):
                # Already in Anthropic block format (from model_dump)
                anthropic_messages.append({"role": "assistant", "content": content})
            elif isinstance(content, str):
                anthropic_messages.append({"role": "assistant", "content": content})
            else:
                # Reconstruct from tool_calls if present
                blocks: list[dict] = []
                if content:
                    blocks.append({"type": "text", "text": content})
                tool_calls = msg.get("tool_calls", [])
                if tool_calls:
                    import json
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
            # Anthropic uses role="user" with tool_result content blocks
            tool_call_id = msg.get("tool_call_id", "")
            tool_content = msg.get("content", "")
            # If the last message is already a user message with tool_result blocks,
            # append to it. Otherwise create a new one.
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
                    "content": [
                        {
                            "type": "tool_result",
                            "tool_use_id": tool_call_id,
                            "content": tool_content,
                        }
                    ],
                })

        elif role == "user":
            anthropic_messages.append({"role": "user", "content": msg["content"]})

    system = "\n\n".join(system_parts) if system_parts else None
    return system, anthropic_messages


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
    """Call the LLM via the Anthropic SDK.

    Accepts the same message format the codebase already uses (OpenAI-style
    with role="system" messages) and transparently converts to Anthropic format.

    For streaming, returns an async iterator yielding StreamDelta objects.

    Parameters
    ----------
    model : str
        Model identifier (e.g., "MiniMax-M2.5-highspeed", "claude-sonnet-4-20250514").
    messages : list[dict]
        Conversation messages. System messages are extracted automatically.
    system : str, optional
        Explicit system prompt (takes precedence over system messages in ``messages``).
    max_tokens : int
        Maximum tokens in the response.
    stream : bool
        Whether to stream the response.
    tools : list[dict], optional
        Tool definitions in OpenAI function-calling format.
    tool_choice : str | dict, optional
        Tool choice strategy ("auto", "none", or specific tool).
    temperature : float, optional
        Sampling temperature.
    response_format : dict, optional
        Ignored (Anthropic SDK doesn't support this directly; JSON mode is
        handled via system prompts).
    extra_body : dict, optional
        Legacy litellm parameter. ``reasoning_split`` is converted to
        Anthropic ``thinking`` parameter.
    thinking : dict, optional
        Anthropic thinking/extended-thinking configuration.
    """
    client = _client_for_model(model)

    # Convert messages: extract system prompt, translate tool messages
    extracted_system, converted_messages = _convert_messages(messages)

    # Explicit system param takes precedence
    final_system = system if system is not None else extracted_system

    # Convert tools from OpenAI to Anthropic format
    anthropic_tools = _convert_tools_to_anthropic(tools)

    # Handle extra_body reasoning_split -> thinking conversion
    if extra_body and extra_body.get("reasoning_split") and thinking is None:
        thinking = {"type": "enabled", "budget_tokens": max_tokens}

    # Build kwargs
    kwargs: dict = {
        "model": model,
        "messages": converted_messages,
        "max_tokens": max_tokens,
    }
    if final_system:
        kwargs["system"] = final_system
    if anthropic_tools:
        kwargs["tools"] = anthropic_tools
    if tool_choice is not None:
        if tool_choice == "none":
            # Remove tools entirely when tool_choice is "none"
            kwargs.pop("tools", None)
        elif tool_choice == "auto":
            kwargs["tool_choice"] = {"type": "auto"}
        elif isinstance(tool_choice, dict):
            kwargs["tool_choice"] = tool_choice
    if temperature is not None:
        # Anthropic doesn't allow temperature with thinking
        if thinking is None:
            kwargs["temperature"] = temperature
    if thinking:
        kwargs["thinking"] = thinking
        # When thinking is enabled, max_tokens must account for thinking budget
        # The Anthropic API requires max_tokens >= budget_tokens
        budget = thinking.get("budget_tokens", 0)
        if budget and kwargs["max_tokens"] < budget + 1024:
            kwargs["max_tokens"] = budget + 1024

    if stream:
        return AsyncStreamIterator(client, kwargs)

    # Non-streaming call
    response = await client.messages.create(**kwargs)
    return _wrap_response(response)


def _wrap_response(response) -> LLMResponse:
    """Convert Anthropic response to our wrapper format."""
    text_parts: list[str] = []
    tool_calls: list[ToolCall] = []

    for block in response.content:
        if block.type == "text":
            text_parts.append(block.text)
        elif block.type == "tool_use":
            import json
            tool_calls.append(ToolCall(
                id=block.id,
                function=ToolCallFunction(
                    name=block.name,
                    arguments=json.dumps(block.input),
                ),
            ))

    content = "\n".join(text_parts) if text_parts else None
    msg = ResponseMessage(
        content=content,
        tool_calls=tool_calls if tool_calls else None,
    )
    return LLMResponse(choices=[ResponseChoice(message=msg)])


# ── Streaming ──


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


class AsyncStreamIterator:
    """Async iterator that wraps Anthropic streaming into the format callers expect."""

    def __init__(self, client: anthropic.AsyncAnthropic, kwargs: dict):
        self._client = client
        self._kwargs = kwargs
        self._stream = None

    def __aiter__(self):
        return self._iterate()

    async def _iterate(self):
        async with self._client.messages.stream(**self._kwargs) as stream:
            async for event in stream:
                if hasattr(event, "type"):
                    if event.type == "content_block_delta":
                        if hasattr(event.delta, "text"):
                            yield StreamChunk(
                                choices=[StreamChoice(delta=StreamDelta(content=event.delta.text))]
                            )
