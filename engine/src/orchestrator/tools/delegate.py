"""Delegate sub-investigation to a focused sub-agent."""
import json
import logging
from datetime import UTC

from pydantic import BaseModel, Field

from ...llm_client import acomplete
from .base import BaseTool

logger = logging.getLogger(__name__)

SUB_AGENT_PROMPT = """\
You are a focused sub-investigator. You have been given a specific question or lead to research.

Your job is to gather evidence on this specific question — not to produce a final report. \
Search, read sources, and extract the key facts. Be thorough within your scope but do not \
wander beyond the question you were given.

Report back with:
- KEY FACTS: What you found, with source URLs for each fact.
- CONTRADICTIONS: Where sources disagree on this specific question.
- GAPS: What you looked for but could not find.
- SURPRISE: Anything unexpected that the lead investigator should know about.

You NEVER judge whether sources are trustworthy or whether claims are true. \
You report what you found and where you found it.

Respond with a JSON object:
{
  "facts": [{"statement": "...", "source_url": "...", "source_title": "..."}],
  "contradictions": [{"description": "...", "source_urls": ["..."]}],
  "gaps": ["What you could not find or verify"],
  "surprises": ["Anything unexpected the parent investigator should chase"],
  "sources_consulted": [{"url": "...", "title": "...", "useful": true}]
}
"""


class DelegateInput(BaseModel):
    question: str = Field(
        description=(
            "A specific question or lead to investigate. Be precise — "
            "the sub-agent will focus exclusively on this."
        )
    )
    context: str = Field(
        default="",
        description=(
            "Brief context from your working model that helps the sub-agent "
            "understand why this question matters and what you already know."
        ),
    )
    max_steps: int = Field(
        default=8,
        ge=1,
        le=15,
        description="Maximum tool calls the sub-agent can make (default 8).",
    )


class SubFact(BaseModel):
    statement: str
    source_url: str = ""
    source_title: str = ""


class SubContradiction(BaseModel):
    description: str
    source_urls: list[str] = []


class SubSource(BaseModel):
    url: str
    title: str
    useful: bool = True


class DelegateOutput(BaseModel):
    facts: list[SubFact] = []
    contradictions: list[SubContradiction] = []
    gaps: list[str] = []
    surprises: list[str] = []
    sources_consulted: list[SubSource] = []
    error: str | None = None


class DelegateInvestigationTool(BaseTool):
    name = "delegate"
    description = (
        "Delegate a specific question or lead to a sub-investigator. "
        "Use this when your working model identifies a thread worth pursuing "
        "that would benefit from focused, independent research. The sub-agent "
        "gets its own tool budget and reports back facts, contradictions, gaps, "
        "and surprises. Use this to parallelize your investigation — send out "
        "sub-agents on different leads while you continue thinking about the "
        "bigger picture."
    )

    def __init__(self, model: str, sub_registry: "ToolRegistry", language: str = "en"):
        self.model = model
        self.sub_registry = sub_registry  # must NOT include delegate (no recursion)
        self.language = language

    async def execute(self, input: DelegateInput) -> DelegateOutput:
        from datetime import datetime

        utc_now = datetime.now(UTC)
        date_ctx = (
            f"Current date: {utc_now.strftime('%B %d, %Y')}. "
            f"The current year is {utc_now.year}. "
        )

        user_msg = input.question
        if input.context:
            user_msg = f"Context from lead investigator: {input.context}\n\nQuestion to investigate: {input.question}"

        messages = [
            {"role": "system", "content": f"{date_ctx}\n\n{SUB_AGENT_PROMPT}"},
            {"role": "user", "content": user_msg},
        ]

        tools = self.sub_registry.to_openai_functions()
        steps = 0
        max_steps = input.max_steps

        while steps < max_steps:
            try:
                response = await acomplete(
                    model=self.model,
                    messages=messages,
                    tools=tools if steps < max_steps else None,
                    tool_choice="auto" if steps < max_steps else "none",
                    response_format={"type": "json_object"},
                    max_tokens=4096,
                )
            except Exception as e:
                logger.error("Sub-agent LLM call failed: %s", e)
                return DelegateOutput(error=f"Sub-agent LLM call failed: {e}")

            choice = response.choices[0]
            message = choice.message

            if message.tool_calls:
                messages.append(message.model_dump())

                for tool_call in message.tool_calls:
                    tool_name = tool_call.function.name
                    tool_input = json.loads(tool_call.function.arguments)
                    tool = self.sub_registry.get(tool_name)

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

                    messages.append({
                        "role": "tool",
                        "tool_call_id": tool_call.id,
                        "content": result_str,
                    })
                    steps += 1

                    if steps >= max_steps:
                        break
            else:
                # Sub-agent is done — parse its findings
                return _parse_sub_agent_response(message.content or "")

        # Budget exhausted — ask for findings
        messages.append({
            "role": "user",
            "content": (
                "Your tool budget is used up. Report what you found. "
                "Return ONLY a JSON object with: facts, contradictions, gaps, surprises, sources_consulted."
            ),
        })

        try:
            response = await acomplete(
                model=self.model,
                messages=messages,
                response_format={"type": "json_object"},
                max_tokens=4096,
            )
            return _parse_sub_agent_response(response.choices[0].message.content or "")
        except Exception as e:
            logger.error("Sub-agent synthesis failed: %s", e)
            return DelegateOutput(error=f"Sub-agent synthesis failed: {e}")

    def input_schema(self) -> dict:
        return DelegateInput.model_json_schema()


def _parse_sub_agent_response(content: str) -> DelegateOutput:
    """Parse sub-agent response into structured output."""
    stripped = content.strip()
    if stripped.startswith("```"):
        stripped = stripped.split("\n", 1)[-1].rsplit("```", 1)[0].strip()

    try:
        data = json.loads(stripped)
        return DelegateOutput(
            facts=[
                SubFact(**f) for f in data.get("facts", [])
                if isinstance(f, dict) and "statement" in f
            ],
            contradictions=[
                SubContradiction(**c) for c in data.get("contradictions", [])
                if isinstance(c, dict) and "description" in c
            ],
            gaps=data.get("gaps", []),
            surprises=data.get("surprises", []),
            sources_consulted=[
                SubSource(**s) for s in data.get("sources_consulted", [])
                if isinstance(s, dict) and "url" in s
            ],
        )
    except (json.JSONDecodeError, Exception) as e:
        logger.warning("Failed to parse sub-agent response: %s", e)
        return DelegateOutput(
            facts=[SubFact(statement=content[:500])],
            gaps=["Sub-agent response could not be fully parsed"],
        )
