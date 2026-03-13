"""LLM orchestrator agent with tool-calling loop."""
import json
import uuid
from collections.abc import AsyncGenerator

import litellm

from ..config import settings
from .prompts import DEPTH_INSTRUCTIONS, SYSTEM_PROMPT
from .tools.registry import ToolRegistry, create_default_registry
from .types import (
    InvestigationDepth,
    InvestigationPhase,
    InvestigationRequest,
    InvestigationResult,
)

# Map depth to max tool calls (budget)
DEPTH_BUDGETS = {
    InvestigationDepth.QUICK_CHECK: 5,
    InvestigationDepth.INVESTIGATION: 30,
    InvestigationDepth.DEEP: 100,
}


class InvestigationOrchestrator:
    """LLM agent that orchestrates investigation via tool calls."""

    def __init__(self, registry: ToolRegistry | None = None):
        self.registry = registry or create_default_registry()
        self.model = settings.llm_model

    async def investigate(
        self, request: InvestigationRequest
    ) -> AsyncGenerator[dict, None]:
        """Run an investigation, yielding progress events.

        Yields dicts with:
        - {"event": "phase_start", "phase": "..."}
        - {"event": "tool_call", "tool": "...", "input": {...}}
        - {"event": "tool_result", "tool": "...", "output": {...}}
        - {"event": "synthesis", "result": {...}}
        - {"event": "complete", "result": InvestigationResult}
        - {"event": "error", "message": "..."}
        """
        investigation_id = request.investigation_id or str(uuid.uuid4())
        budget = DEPTH_BUDGETS[request.depth]
        tool_calls_made = 0

        # Build the message history
        messages = [
            {"role": "system", "content": SYSTEM_PROMPT},
            {
                "role": "system",
                "content": DEPTH_INSTRUCTIONS[request.depth.value],
            },
            {"role": "user", "content": request.query},
        ]

        tools = self.registry.to_openai_functions()

        yield {"event": "phase_start", "phase": InvestigationPhase.DECOMPOSE.value}

        while tool_calls_made < budget:
            try:
                response = await litellm.acompletion(
                    model=self.model,
                    messages=messages,
                    tools=tools if tool_calls_made < budget else None,
                    tool_choice="auto" if tool_calls_made < budget else "none",
                    api_key=settings.llm_api_key,
                )
            except Exception as e:
                yield {"event": "error", "message": f"LLM call failed: {e}"}
                return

            choice = response.choices[0]
            message = choice.message

            # If the model wants to call tools
            if message.tool_calls:
                messages.append(message.model_dump())

                for tool_call in message.tool_calls:
                    tool_name = tool_call.function.name
                    tool_input = json.loads(tool_call.function.arguments)

                    # Inject user_id for knowledge tools (multi-tenant data isolation)
                    if tool_name in ("add_to_knowledge", "search_knowledge") and request.user_id:
                        tool_input["user_id"] = request.user_id

                    tool = self.registry.get(tool_name)

                    yield {
                        "event": "tool_call",
                        "tool": tool_name,
                        "input": tool_input,
                    }

                    if tool is None:
                        result_str = json.dumps({"error": f"Unknown tool: {tool_name}"})
                    else:
                        try:
                            # Construct the input model from the tool's input class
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

                    yield {
                        "event": "tool_result",
                        "tool": tool_name,
                        "output": json.loads(result_str),
                    }

                    messages.append({
                        "role": "tool",
                        "tool_call_id": tool_call.id,
                        "content": result_str,
                    })
                    tool_calls_made += 1

            else:
                # Model is done with tools, has a text response
                content = message.content or ""

                # Try to parse as structured result
                try:
                    result_data = json.loads(content)
                    result = InvestigationResult(
                        investigation_id=investigation_id,
                        query=request.query,
                        depth=request.depth,
                        **result_data,
                    )
                except (json.JSONDecodeError, Exception):
                    # Plain text response — wrap as summary
                    result = InvestigationResult(
                        investigation_id=investigation_id,
                        query=request.query,
                        summary=content,
                        depth=request.depth,
                    )

                yield {"event": "complete", "result": result.model_dump()}
                return

        # Budget exhausted — ask for synthesis
        messages.append({
            "role": "user",
            "content": "Tool budget reached. Synthesize your findings now as JSON.",
        })

        try:
            response = await litellm.acompletion(
                model=self.model,
                messages=messages,
                api_key=settings.llm_api_key,
            )
            content = response.choices[0].message.content or ""
            try:
                result_data = json.loads(content)
                result = InvestigationResult(
                    investigation_id=investigation_id,
                    query=request.query,
                    depth=request.depth,
                    **result_data,
                )
            except (json.JSONDecodeError, Exception):
                result = InvestigationResult(
                    investigation_id=investigation_id,
                    query=request.query,
                    summary=content,
                    depth=request.depth,
                )
            yield {"event": "complete", "result": result.model_dump()}
        except Exception as e:
            yield {"event": "error", "message": f"Synthesis failed: {e}"}
