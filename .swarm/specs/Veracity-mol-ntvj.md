# agents/assistant.py — classify_query + plan methods

## Bead: Veracity-mol-ntvj

## What to Build

Create `engine/src/agents/assistant.py` with the AssistantResearcher class. Implement TWO methods only: `classify_query()` and `plan()`. Also define `NextAction` enum and `AssistantDecision` model (used by evaluate/decide in a later bead).

## File: `engine/src/agents/assistant.py`

```python
"""AssistantResearcher — the brain that plans and evaluates."""
import json
import logging
from enum import StrEnum

from pydantic import BaseModel, Field

from ..models.evidence import EvidenceSnapshot
from ..models.inquiry import (
    InquiryEvaluation,
    InquiryRecommendation,
    LineOfInquiry,
)
from ..models.investigation import QueryType, StabilityState, WorkingModel
from ..orchestrator.event_bus import EventBus
from ..orchestrator.tools.registry import ToolRegistry
from .base import BaseAgent

logger = logging.getLogger(__name__)


class NextAction(StrEnum):
    SYNTHESIZE = "synthesize"
    SPAWN_INQUIRIES = "spawn_inquiries"
    INVESTIGATE_FURTHER = "investigate_further"
    KILL_DEAD_END = "kill_dead_end"


class AssistantDecision(BaseModel):
    action: NextAction
    new_inquiries: list[dict] = Field(default_factory=list)
    inquiries_to_kill: list[str] = Field(default_factory=list)
    reasoning: str = ""


class AssistantResearcher(BaseAgent):
    """The brain: classifies, plans, evaluates, decides. Uses strong model."""

    async def classify_query(self, query: str) -> tuple[QueryType, dict]:
        """Phase 0: Classify query type and determine strategy. 1 LLM call."""
        prompt = (
            "Classify this investigation query and determine strategy.\n\n"
            "Respond with JSON:\n"
            '{"query_type": "factual|current_events|contested|adversarial|historical|comparative",\n'
            ' "strategy": {"num_lois": 2-5, "source_types": ["news","academic",...], '
            '"depth_notes": "brief strategy notes"}}\n\n'
            "Query types:\n"
            "- factual: straightforward facts (few LOIs, primary sources)\n"
            "- current_events: recent happenings (news sources, recency matters)\n"
            "- contested: multiple sides disagree (need adversarial search)\n"
            "- adversarial: deliberately misleading topic (extra skepticism)\n"
            "- historical: past events (archives, academic sources)\n"
            "- comparative: comparing things (structured parallel LOIs)\n"
        )

        content = await self._call_llm(
            system_prompt=prompt,
            user_content=query,
            response_format={"type": "json_object"},
        )

        try:
            data = json.loads(content)
            qt = QueryType(data.get("query_type", "factual"))
            strategy = data.get("strategy", {})
        except (json.JSONDecodeError, ValueError):
            qt = QueryType.FACTUAL
            strategy = {"num_lois": 3, "source_types": ["news"]}

        await self.event_bus.emit("query_classified", {
            "type": qt.value,
            "strategy": strategy,
        })

        return qt, strategy

    async def plan(
        self, query: str, query_type: QueryType, strategy: dict
    ) -> list[LineOfInquiry]:
        """Phase 1: Decompose query into lines of inquiry. 1 LLM call."""
        prompt = (
            "Decompose the query into specific lines of inquiry (LOIs). "
            "Each LOI is a focused question a junior researcher will investigate.\n\n"
            f"Query type: {query_type.value}\n"
            f"Strategy: {json.dumps(strategy)}\n\n"
            "Respond with JSON:\n"
            '{"lines_of_inquiry": [\n'
            '  {"question": "...", "context": "...", "hypothesis": "...", '
            '"source_types_needed": ["news","academic"], "priority": 1-10}\n'
            "]}\n\n"
            "Rules:\n"
            "- Each LOI must be independently researchable\n"
            "- Include at least one adversarial LOI (seek counter-evidence)\n"
            "- Priority 1 = most important, 10 = least\n"
        )

        content = await self._call_llm(
            system_prompt=prompt,
            user_content=query,
            response_format={"type": "json_object"},
        )

        lois = []
        try:
            data = json.loads(content)
            for item in data.get("lines_of_inquiry", []):
                loi = LineOfInquiry(
                    question=item["question"],
                    context=item.get("context", ""),
                    hypothesis=item.get("hypothesis", ""),
                    source_types_needed=item.get("source_types_needed", []),
                    priority=item.get("priority", 5),
                )
                lois.append(loi)
                await self.event_bus.emit("inquiry_planned", {
                    "id": loi.id,
                    "question": loi.question,
                    "priority": loi.priority,
                    "hypothesis": loi.hypothesis,
                })
        except (json.JSONDecodeError, KeyError) as e:
            logger.warning("Failed to parse plan: %s", e)
            loi = LineOfInquiry(question=query, priority=1)
            lois.append(loi)

        return lois
```

## Notes

- The `evaluate_findings`, `update_working_model`, and `decide_next_action` methods will be added in a LATER bead
- `NextAction` and `AssistantDecision` are defined here so they're available when the later bead adds methods
- Unused imports (EvidenceSnapshot, InquiryEvaluation, etc.) are intentionally included for the next bead
