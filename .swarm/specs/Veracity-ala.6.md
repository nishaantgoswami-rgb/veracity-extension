# agents/base.py — BaseAgent tool-calling loop

## Bead: Veracity-ala.6

## What to Build

Create `engine/src/agents/base.py` — extract the core tool-calling loop from the existing `engine/src/orchestrator/agent.py` into a reusable base class.

**IMPORTANT**: The existing `engine/src/agents/` directory contains Cognee DataPoint extraction agents (source_hunter.py, claim_verifier.py, etc.). These are knowledge graph models, NOT LLM agents. Your new `base.py` goes in the SAME directory but is a different concept — an LLM agent base class.

## File: `engine/src/agents/base.py`

```python
"""Base agent with reusable LLM tool-calling loop."""
import json
import logging
import uuid

import litellm

from ..orchestrator.event_bus import EventBus
from ..orchestrator.tools.registry import ToolRegistry

logger = logging.getLogger(__name__)


class BaseAgent:
    """Base class for LLM agents with tool-calling capability.

    Extracts the core tool-calling loop pattern from the v1
    InvestigationOrchestrator. Subclasses customize system prompts,
    tool sets, and post-processing.
    """

    def __init__(
        self,
        model: str,
        registry: ToolRegistry,
        event_bus: EventBus,
        agent_id: str | None = None,
    ):
        self.model = model
        self.registry = registry
        self.event_bus = event_bus
        self.agent_id = agent_id or str(uuid.uuid4())[:8]

    async def run_tool_loop(
        self,
        system_prompt: str,
        messages: list[dict],
        max_tool_calls: int = 8,
        response_format: dict | None = None,
    ) -> tuple[str, int]:
        """Run the LLM tool-calling loop.

        Args:
            system_prompt: System message content.
            messages: Initial messages (user message(s)).
            max_tool_calls: Budget for tool calls.
            response_format: Optional response format (e.g. {"type": "json_object"}).

        Returns:
            Tuple of (final_content, tool_calls_used).
        """
        full_messages = [
            {"role": "system", "content": system_prompt},
            *messages,
        ]

        tools = self.registry.to_openai_functions() if self.registry.all_tools() else None
        tool_calls_used = 0

        while tool_calls_used < max_tool_calls:
            try:
                kwargs = {
                    "model": self.model,
                    "messages": full_messages,
                    "max_tokens": 8192,
                }
                if tools and tool_calls_used < max_tool_calls:
                    kwargs["tools"] = tools
                    kwargs["tool_choice"] = "auto"
                if response_format:
                    kwargs["response_format"] = response_format

                response = await litellm.acompletion(**kwargs)
            except Exception as e:
                logger.error("[%s] LLM call failed: %s", self.agent_id, e)
                await self.event_bus.emit("error", {
                    "agent_id": self.agent_id,
                    "message": f"LLM call failed: {e}",
                })
                return "", tool_calls_used

            choice = response.choices[0]
            message = choice.message

            if message.tool_calls:
                full_messages.append(message.model_dump())

                for tool_call in message.tool_calls:
                    tool_name = tool_call.function.name
                    try:
                        tool_input = json.loads(tool_call.function.arguments)
                    except json.JSONDecodeError:
                        tool_input = {}

                    tool = self.registry.get(tool_name)

                    await self.event_bus.emit("tool_call", {
                        "agent_id": self.agent_id,
                        "tool": tool_name,
                        "input": tool_input,
                    })

                    if tool is None:
                        result_str = json.dumps({"error": f"Unknown tool: {tool_name}"})
                    else:
                        try:
                            input_cls = type(tool).execute.__annotations__.get("input")
                            if input_cls and hasattr(input_cls, "model_validate"):
                                typed_input = input_cls.model_validate(tool_input)
                            else:
                                typed_input = tool_input
                            result = await tool.execute(typed_input)
                            if hasattr(result, "model_dump_json"):
                                result_str = result.model_dump_json()
                            else:
                                result_str = json.dumps(result)
                        except Exception as e:
                            result_str = json.dumps({"error": str(e)})

                    await self.event_bus.emit("tool_result", {
                        "agent_id": self.agent_id,
                        "tool": tool_name,
                        "output": json.loads(result_str) if result_str.startswith("{") else result_str,
                    })

                    full_messages.append({
                        "role": "tool",
                        "tool_call_id": tool_call.id,
                        "content": result_str,
                    })
                    tool_calls_used += 1

                    if tool_calls_used >= max_tool_calls:
                        break
            else:
                # Model is done with tools — return final content
                return message.content or "", tool_calls_used

        # Budget exhausted — ask for final response
        full_messages.append({
            "role": "user",
            "content": "Your tool budget is exhausted. Provide your final response now.",
        })

        try:
            kwargs = {
                "model": self.model,
                "messages": full_messages,
                "max_tokens": 8192,
            }
            if response_format:
                kwargs["response_format"] = response_format
            response = await litellm.acompletion(**kwargs)
            return response.choices[0].message.content or "", tool_calls_used
        except Exception as e:
            logger.error("[%s] Final response failed: %s", self.agent_id, e)
            return "", tool_calls_used

    async def _call_llm(
        self,
        system_prompt: str,
        user_content: str,
        response_format: dict | None = None,
    ) -> str:
        """Single LLM call with no tools. Used by thinking-only agents."""
        try:
            kwargs = {
                "model": self.model,
                "messages": [
                    {"role": "system", "content": system_prompt},
                    {"role": "user", "content": user_content},
                ],
                "max_tokens": 8192,
            }
            if response_format:
                kwargs["response_format"] = response_format
            response = await litellm.acompletion(**kwargs)
            return response.choices[0].message.content or ""
        except Exception as e:
            logger.error("[%s] LLM call failed: %s", self.agent_id, e)
            await self.event_bus.emit("error", {
                "agent_id": self.agent_id,
                "message": f"LLM call failed: {e}",
            })
            return ""
```

## Key Design Decisions

1. **`run_tool_loop()`** — the core loop extracted from `agent.py` lines 91-196. Same pattern: call LLM → parse tool_calls → execute → append results → re-call LLM.

2. **`_call_llm()`** — single-shot LLM call for thinking-only agents (Assistant, Synthesizer, Critic). These agents don't use tools (or only optionally).

3. **Tool input parsing** — preserves the exact pattern from agent.py: `type(tool).execute.__annotations__.get("input")` for input class discovery.

4. **EventBus integration** — emits `tool_call` and `tool_result` events so the InvestigationRunner can stream SSE.

5. **user_id injection** for knowledge tools is NOT in BaseAgent — that's the JuniorResearcher's responsibility (it knows the investigation context).

## Do NOT modify

- `engine/src/orchestrator/agent.py` — leave v1 intact until integration task (.12)
- `engine/src/orchestrator/tools/delegate.py` — leave intact until integration
