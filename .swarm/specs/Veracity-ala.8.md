# agents/assistant.py — AssistantResearcher

## Bead: Veracity-ala.8

## What to Build

Create `engine/src/agents/assistant.py` — the "brain" agent that classifies queries, plans investigations, evaluates findings, and decides next actions. Uses strong model. Primarily a thinking agent — NO tools except optional search_knowledge.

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
from .junior import JuniorReport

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
        """Phase 0: Classify query type and determine strategy."""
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
        """Phase 1: Decompose query into lines of inquiry."""
        prompt = (
            "You are planning an investigation. Decompose the query into "
            "specific lines of inquiry (LOIs). Each LOI is a focused question "
            "that a junior researcher will independently investigate.\n\n"
            f"Query type: {query_type.value}\n"
            f"Strategy: {json.dumps(strategy)}\n\n"
            "Respond with JSON:\n"
            '{"lines_of_inquiry": [\n'
            '  {"question": "...", "context": "...", "hypothesis": "...", '
            '"source_types_needed": ["news","academic"], "priority": 1-10}\n'
            "]}\n\n"
            "Guidelines:\n"
            "- Each LOI should be independently researchable\n"
            "- Include at least one adversarial LOI (seek counter-evidence)\n"
            "- Priority 1 = most important, 10 = least\n"
            "- For contested topics: include LOIs for each major perspective\n"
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
            # Fallback: single LOI with the original query
            loi = LineOfInquiry(question=query, priority=1)
            lois.append(loi)

        return lois

    async def evaluate_findings(
        self,
        reports: list[JuniorReport],
        working_model: WorkingModel,
        evidence_snapshot: EvidenceSnapshot,
    ) -> list[InquiryEvaluation]:
        """Phase 3: Evaluate each junior's report."""
        prompt = (
            "Evaluate the findings from junior researchers. For each report, assess:\n"
            "- Did it advance our understanding?\n"
            "- What are the key findings?\n"
            "- What gaps remain?\n"
            "- Should we investigate further, try a new angle, or mark as dead end?\n\n"
            "Current working model:\n"
            f"Summary: {working_model.summary}\n"
            f"Confidence: {working_model.confidence}\n"
            f"Key claims: {working_model.key_claims}\n"
            f"Open questions: {working_model.open_questions}\n\n"
            f"Evidence store has {evidence_snapshot.evidence_count} pieces of evidence "
            f"and {evidence_snapshot.claim_count} claims.\n\n"
            "Respond with JSON:\n"
            '{"evaluations": [\n'
            '  {"loi_id": "...", "advanced_understanding": true/false, '
            '"key_findings": [...], "gaps_remaining": [...], '
            '"confidence_delta": -1.0 to 1.0, '
            '"recommendation": "sufficient|investigate_further|new_angle|dead_end", '
            '"spawn_new_inquiries": ["new question to ask", ...]}\n'
            "]}\n"
        )

        reports_data = [r.model_dump() for r in reports]
        content = await self._call_llm(
            system_prompt=prompt,
            user_content=json.dumps({"reports": reports_data}),
            response_format={"type": "json_object"},
        )

        evaluations = []
        try:
            data = json.loads(content)
            for item in data.get("evaluations", []):
                ev = InquiryEvaluation(
                    advanced_understanding=item.get("advanced_understanding", False),
                    key_findings=item.get("key_findings", []),
                    gaps_remaining=item.get("gaps_remaining", []),
                    confidence_delta=item.get("confidence_delta", 0.0),
                    recommendation=InquiryRecommendation(
                        item.get("recommendation", "sufficient")
                    ),
                    spawn_new_inquiries=item.get("spawn_new_inquiries", []),
                )
                evaluations.append(ev)
        except (json.JSONDecodeError, ValueError) as e:
            logger.warning("Failed to parse evaluations: %s", e)

        return evaluations

    async def update_working_model(
        self,
        working_model: WorkingModel,
        evaluations: list[InquiryEvaluation],
        evidence_snapshot: EvidenceSnapshot,
    ) -> WorkingModel:
        """Update the working model based on evaluations."""
        prompt = (
            "Update the working model based on new evaluation results.\n\n"
            "Respond with JSON:\n"
            '{"summary": "updated prose summary", "confidence": 0.0-1.0, '
            '"stability": "shifting|stabilizing|stable", '
            '"key_claims": [...], "open_questions": [...], '
            '"contradictions": [{"evidence_id_1": "...", "evidence_id_2": "...", '
            '"description": "..."}]}\n'
        )

        content = await self._call_llm(
            system_prompt=prompt,
            user_content=json.dumps({
                "current_model": working_model.model_dump(),
                "evaluations": [e.model_dump() for e in evaluations],
                "evidence_count": evidence_snapshot.evidence_count,
                "claim_count": evidence_snapshot.claim_count,
            }),
            response_format={"type": "json_object"},
        )

        try:
            data = json.loads(content)
            working_model.summary = data.get("summary", working_model.summary)
            working_model.confidence = data.get("confidence", working_model.confidence)
            working_model.stability = StabilityState(
                data.get("stability", working_model.stability.value)
            )
            working_model.key_claims = data.get("key_claims", working_model.key_claims)
            working_model.open_questions = data.get("open_questions", working_model.open_questions)
            working_model.iteration += 1
        except (json.JSONDecodeError, ValueError) as e:
            logger.warning("Failed to update working model: %s", e)

        await self.event_bus.emit("working_model_updated", {
            "confidence": working_model.confidence,
            "stability": working_model.stability.value,
            "iteration": working_model.iteration,
            "key_claims_count": len(working_model.key_claims),
        })

        return working_model

    async def decide_next_action(
        self,
        working_model: WorkingModel,
        evaluations: list[InquiryEvaluation],
    ) -> AssistantDecision:
        """Decide whether to synthesize, spawn more inquiries, or continue."""
        prompt = (
            "Based on the working model and evaluations, decide next action:\n"
            "- synthesize: enough evidence gathered, ready for synthesis\n"
            "- spawn_inquiries: need to investigate new angles (provide questions)\n"
            "- investigate_further: existing LOIs need more depth\n"
            "- kill_dead_end: all avenues exhausted\n\n"
            "Respond with JSON:\n"
            '{"action": "synthesize|spawn_inquiries|investigate_further|kill_dead_end", '
            '"new_inquiries": [{"question": "...", "context": "...", "priority": 5}], '
            '"inquiries_to_kill": ["loi_id_1"], '
            '"reasoning": "why this action"}\n'
        )

        content = await self._call_llm(
            system_prompt=prompt,
            user_content=json.dumps({
                "working_model": working_model.model_dump(),
                "evaluations": [e.model_dump() for e in evaluations],
            }),
            response_format={"type": "json_object"},
        )

        try:
            data = json.loads(content)
            return AssistantDecision(
                action=NextAction(data.get("action", "synthesize")),
                new_inquiries=data.get("new_inquiries", []),
                inquiries_to_kill=data.get("inquiries_to_kill", []),
                reasoning=data.get("reasoning", ""),
            )
        except (json.JSONDecodeError, ValueError):
            return AssistantDecision(action=NextAction.SYNTHESIZE)
```

## Notes

- Each public method is a single LLM call (except evaluate_findings which may become 2 if working model update is included)
- Uses `_call_llm()` from BaseAgent — no tools needed
- All responses are JSON-parsed with fallback defaults
- Events emitted at each phase for SSE streaming
- The empty ToolRegistry can be passed if search_knowledge is not needed
