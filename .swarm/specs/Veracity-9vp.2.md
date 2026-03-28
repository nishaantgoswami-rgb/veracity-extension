# Orchestrator Core: LLM Agent with Tool Dispatch and Depth Control

## Bead: Veracity-9vp.2

## Goal
Build the core orchestrator: an LLM agent that receives a query and investigation depth, reasons about what to investigate, and dispatches tools in a loop until it has enough information to synthesize a result. Uses litellm for model-agnostic LLM calls. Investigation depth controls the tool budget.

## Files to Create
- `engine/src/orchestrator/agent.py` — the main orchestrator agent
- `engine/src/orchestrator/types.py` — investigation types (request, result, depth)
- `engine/src/orchestrator/prompts.py` — system prompts for the orchestrator

## Files to Modify
- `engine/pyproject.toml` — add `litellm` dependency
- `engine/src/orchestrator/__init__.py` — re-export orchestrator types

## Requirements

### 1. Add litellm Dependency

In `engine/pyproject.toml`:
```toml
dependencies = [
    # ... existing ...
    "litellm>=1.55.0",
]
```

### 2. Investigation Types (`engine/src/orchestrator/types.py`)

```python
"""Types for investigation requests and results."""
from enum import Enum
from pydantic import BaseModel, Field


class InvestigationDepth(str, Enum):
    QUICK_CHECK = "quick_check"
    INVESTIGATION = "investigation"
    DEEP = "deep"


class InvestigationRequest(BaseModel):
    query: str
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION
    user_id: str = ""
    investigation_id: str = ""  # assigned by the API layer


class InvestigationPhase(str, Enum):
    DECOMPOSE = "decompose"
    SEARCH = "search"
    EXTRACT = "extract"
    ANALYZE = "analyze"
    SYNTHESIZE = "synthesize"
    COMPLETE = "complete"


class ClaimResult(BaseModel):
    text: str
    status: str  # verified, disputed, unverified, opinion
    confidence: float = 0.5
    evidence: list[dict] = Field(default_factory=list)


class SourceResult(BaseModel):
    url: str
    title: str
    source_type: str
    credibility_indicators: dict = Field(default_factory=dict)


class InvestigationResult(BaseModel):
    investigation_id: str
    query: str
    summary: str = ""
    claims: list[ClaimResult] = Field(default_factory=list)
    sources: list[SourceResult] = Field(default_factory=list)
    narratives: list[dict] = Field(default_factory=list)
    timeline: list[dict] = Field(default_factory=list)
    gaps: list[str] = Field(default_factory=list)
    follow_up_questions: list[str] = Field(default_factory=list)
    phase: InvestigationPhase = InvestigationPhase.COMPLETE
    depth: InvestigationDepth = InvestigationDepth.INVESTIGATION
```

### 3. System Prompts (`engine/src/orchestrator/prompts.py`)

```python
"""System prompts for the investigation orchestrator."""

SYSTEM_PROMPT = """You are Veracity's investigation orchestrator. You receive a user's query and must investigate it thoroughly using the available tools.

Your approach:
1. DECOMPOSE: Break the query into sub-questions that need answers.
2. SEARCH: Use search_web to find relevant sources for each sub-question.
3. EXTRACT: Use scrape_url to get full article text from the best sources, then add_to_knowledge to build the knowledge graph, and extract_claims to identify assertions.
4. ANALYZE: Use search_knowledge to cross-reference claims and find patterns.
5. SYNTHESIZE: When you have enough evidence, synthesize your findings.

Rules:
- You NEVER evaluate whether a source is trustworthy or a claim is true. You show the shape of evidence. The user decides.
- You trace claims to their primary sources.
- You detect structural patterns: citation chains, framing differences, omissions, contradictions.
- You maintain multiple working theories with equal standing.
- Evidence has a lifecycle: active, superseded, retracted, negated, fabricated, recontextualized.

When you're ready to synthesize, return a JSON object with your findings (summary, claims, sources, narratives, timeline, gaps, follow_up_questions).
"""

DEPTH_INSTRUCTIONS = {
    "quick_check": (
        "DEPTH: Quick Check. Use at most 2 search_web calls and no scrape_url calls. "
        "Give a fast, factual overview. Do not deep dive."
    ),
    "investigation": (
        "DEPTH: Investigation. Use the full tool set. Search multiple angles, scrape "
        "top sources, extract claims, cross-reference via knowledge graph. "
        "Aim for 5-10 sources and thorough analysis."
    ),
    "deep": (
        "DEPTH: Deep Investigation. Use the full tool set with iterative refinement. "
        "After initial analysis, identify gaps and investigate further. Keep going "
        "until you reach diminishing returns or have covered all angles. "
        "Aim for 15+ sources and exhaustive analysis."
    ),
}
```

### 4. Orchestrator Agent (`engine/src/orchestrator/agent.py`)

```python
"""LLM orchestrator agent with tool-calling loop."""
import json
import uuid
from typing import AsyncGenerator

import litellm

from .tools.registry import ToolRegistry, create_default_registry
from .types import (
    InvestigationDepth,
    InvestigationPhase,
    InvestigationRequest,
    InvestigationResult,
)
from .prompts import SYSTEM_PROMPT, DEPTH_INSTRUCTIONS
from ..config import settings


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
                            result_str = result.model_dump_json() if hasattr(result, "model_dump_json") else json.dumps(result)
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
```

### 5. Update Orchestrator Init

```python
# engine/src/orchestrator/__init__.py
from .agent import InvestigationOrchestrator
from .types import (
    InvestigationDepth,
    InvestigationPhase,
    InvestigationRequest,
    InvestigationResult,
)
from .tools.registry import ToolRegistry, create_default_registry

__all__ = [
    "InvestigationOrchestrator",
    "InvestigationDepth",
    "InvestigationPhase",
    "InvestigationRequest",
    "InvestigationResult",
    "ToolRegistry",
    "create_default_registry",
]
```

## Acceptance Criteria
- [ ] `litellm` added to `pyproject.toml` dependencies
- [ ] `InvestigationOrchestrator` class with `investigate()` async generator method
- [ ] `investigate()` yields progress events (phase_start, tool_call, tool_result, complete, error)
- [ ] Depth controls tool budget: Quick Check (5), Investigation (30), Deep (100)
- [ ] Tool dispatch loop: LLM reasons, calls tools, receives results, continues
- [ ] Budget exhaustion triggers forced synthesis
- [ ] System prompt instructs LLM on investigation methodology (no truth judgments)
- [ ] All types are Pydantic models with proper validation
- [ ] No hardcoded API keys (uses `settings.llm_api_key`)

## Reference
See `docs/0014-investigation-engine-cognee.md` section 2 for the orchestrator design.
