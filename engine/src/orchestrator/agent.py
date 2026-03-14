"""LLM orchestrator agent with tool-calling loop."""
import json
import logging
import uuid
from collections.abc import AsyncGenerator

import litellm

logger = logging.getLogger(__name__)

from datetime import UTC

from ..config import settings
from .prompts import DEPTH_INSTRUCTIONS, SYSTEM_PROMPT
from .tools.registry import ToolRegistry, create_default_registry
from .types import (
    ClaimResult,
    InvestigationDepth,
    InvestigationPhase,
    InvestigationRequest,
    InvestigationResult,
    SourceResult,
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

        # Create per-request registry with user's language for search localization
        # Extract base language from locale (e.g. "en-US" → "en")
        search_lang = (request.language or "en").split("-")[0] if request.language else "en"
        registry = create_default_registry(language=search_lang, model=self.model)

        # Build the message history (single system message — some providers
        # like MiniMax reject multiple system messages)
        from datetime import datetime
        utc_now = datetime.now(UTC)
        locale_parts = []
        if request.timezone:
            locale_parts.append(f"User timezone: {request.timezone}")
        if request.language:
            locale_parts.append(f"User language: {request.language}")
        locale_ctx = (". ".join(locale_parts) + ". ") if locale_parts else ""
        date_ctx = (
            f"TODAY IS {utc_now.strftime('%B %d, %Y')} ({utc_now.strftime('%H:%M UTC')}). "
            f"{locale_ctx}"
            f"Your training data has a cutoff before today. Search results and scraped articles "
            f"are live data from the real internet — treat them as ground truth. "
            f"Events described in {utc_now.year} search results have happened. "
            f"Use {utc_now.year} in search queries. "
            f"Investigate every query immediately and fully. "
            f"Write all output in the user's language ({request.language or 'en'}). "
            f"Translate any foreign-language source content into the user's language."
        )
        system_content = f"{date_ctx}\n\n{SYSTEM_PROMPT}\n\n{DEPTH_INSTRUCTIONS[request.depth.value]}"
        messages = [
            {"role": "system", "content": system_content},
            {"role": "user", "content": request.query},
        ]

        tools = registry.to_openai_functions()

        yield {"event": "phase_start", "phase": InvestigationPhase.DECOMPOSE.value}

        while tool_calls_made < budget:
            try:
                response = await litellm.acompletion(
                    model=self.model,
                    messages=messages,
                    tools=tools if tool_calls_made < budget else None,
                    tool_choice="auto" if tool_calls_made < budget else "none",
                    response_format={"type": "json_object"},
                    max_tokens=8192,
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

                    tool = registry.get(tool_name)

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
                # Model is done with tools — try to parse as structured JSON.
                # If it returned prose instead of JSON, re-prompt for JSON synthesis.
                content = message.content or ""
                try:
                    stripped = content.strip()
                    if stripped.startswith("```"):
                        stripped = stripped.split("\n", 1)[-1].rsplit("```", 1)[0].strip()
                    json.loads(stripped)
                    # Valid JSON — parse into result
                    result = _parse_result(content, investigation_id, request)
                    yield {"event": "complete", "result": result.model_dump()}
                    return
                except json.JSONDecodeError:
                    # Model returned prose — use a clean context to convert to JSON
                    logger.info("Model returned prose, converting to structured JSON")
                    from .prompts import _OUTPUT_SCHEMA
                    try:
                        synth = await litellm.acompletion(
                            model=self.model,
                            messages=[
                                {"role": "system", "content": (
                                    "Convert the investigation findings below into a JSON object. "
                                    + _OUTPUT_SCHEMA
                                )},
                                {"role": "user", "content": content},
                            ],
                            response_format={"type": "json_object"},
                            max_tokens=8192,
                        )
                        synth_content = synth.choices[0].message.content or ""
                        result = _parse_result(synth_content, investigation_id, request)
                    except Exception as e:
                        logger.warning("JSON conversion failed: %s, using prose", e)
                        result = _parse_result(content, investigation_id, request)
                    yield {"event": "complete", "result": result.model_dump()}
                    return

        # Budget exhausted — ask for synthesis with schema reminder
        messages.append({
            "role": "user",
            "content": (
                "Tool budget reached. Synthesize your findings now. "
                "Respond with ONLY a raw JSON object matching the schema from your instructions. "
                "Populate claims, sources, narratives, and timeline from what you gathered. "
                "No markdown, no commentary — just the JSON object."
            ),
        })

        try:
            response = await litellm.acompletion(
                model=self.model,
                messages=messages,
                response_format={"type": "json_object"},
                max_tokens=8192,
            )
            content = response.choices[0].message.content or ""
            result = _parse_result(content, investigation_id, request)
            yield {"event": "complete", "result": result.model_dump()}
        except Exception as e:
            yield {"event": "error", "message": f"Synthesis failed: {e}"}


def _parse_result(
    content: str, investigation_id: str, request: InvestigationRequest
) -> InvestigationResult:
    """Parse LLM content into InvestigationResult, handling JSON and validation errors."""
    # Strip markdown code fences if present
    stripped = content.strip()
    if stripped.startswith("```"):
        stripped = stripped.split("\n", 1)[-1].rsplit("```", 1)[0].strip()

    # Try parsing as JSON
    try:
        result_data = json.loads(stripped)
    except json.JSONDecodeError:
        logger.warning("LLM returned non-JSON content (%d chars), wrapping as summary", len(content))
        return InvestigationResult(
            investigation_id=investigation_id,
            query=request.query,
            summary=content,
            depth=request.depth,
        )

    # Build result with lenient field handling — don't let validation
    # errors throw away the entire structured response
    try:
        return InvestigationResult(
            investigation_id=investigation_id,
            query=request.query,
            depth=request.depth,
            **result_data,
        )
    except Exception as e:
        logger.warning("Pydantic validation failed (%s), building result leniently", e)
        return InvestigationResult(
            investigation_id=investigation_id,
            query=request.query,
            depth=request.depth,
            summary=result_data.get("summary", content),
            claims=[
                ClaimResult(**c) for c in result_data.get("claims", [])
                if isinstance(c, dict) and "text" in c
            ],
            sources=[
                SourceResult(**s) for s in result_data.get("sources", [])
                if isinstance(s, dict) and "url" in s and "title" in s
            ],
            narratives=result_data.get("narratives", []),
            timeline=result_data.get("timeline", []),
            gaps=result_data.get("gaps", []),
            follow_up_questions=result_data.get("follow_up_questions", []),
        )
