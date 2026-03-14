"""Synthesizer — converts evidence into structured investigation results."""

import json
import logging

from ..config import settings
from ..models.evidence import EvidenceSnapshot
from ..models.investigation import WorkingModel
from ..models.request import InvestigationRequest
from ..models.results import InvestigationResult
from ..orchestrator.event_bus import EventBus
from ..orchestrator.prompts import _OUTPUT_SCHEMA
from ..orchestrator.tools.registry import ToolRegistry
from .base import BaseAgent

logger = logging.getLogger(__name__)


class Synthesizer(BaseAgent):
    """Synthesis specialist agent that produces structured investigation results.

    The synthesizer receives a frozen evidence snapshot and working model from
    the investigation process. It does NOT search or gather evidence — that
    work is done by other agents. Its role is to organize, analyze, and present
    the findings in a structured JSON format.

    This decoupling means that LLM safety refusals during search/gather don't
    affect synthesis quality — the synthesizer works from a captured snapshot.
    """

    SYSTEM_PROMPT = f"""\
You are a synthesis specialist. You receive raw evidence and a working model
from an investigation team. Your job is to produce a structured JSON report.

You do NOT search or gather — that work is done. You organize, analyze, and present.

{_OUTPUT_SCHEMA}

ADDITIONAL SYNTHESIS RULES:
- Your evidence comes from the evidence snapshot, not from your training data
- Cross-reference the working model's key claims against the evidence
- If the working model flags contradictions, ensure they appear in the output
- Fill every field — use empty arrays if nothing found for a category
- Write all output in the user's language
"""

    def __init__(self, event_bus: EventBus, model: str | None = None):
        # Synthesizer uses empty registry — no tools, just reasoning
        super().__init__(
            model=model or settings.strong_model,
            registry=ToolRegistry(),  # Empty registry — no tools
            event_bus=event_bus,
            agent_id="synthesizer",
        )

    async def synthesize(
        self,
        evidence_snapshot: EvidenceSnapshot,
        working_model: WorkingModel,
        request: InvestigationRequest,
    ) -> InvestigationResult:
        """Produce structured InvestigationResult from evidence + working model."""
        await self.event_bus.emit("synthesis_started", {})

        # Build user content from evidence + working model
        user_content = json.dumps(
            {
                "query": request.query,
                "working_model": working_model.model_dump(),
                "evidence": [e.model_dump() for e in evidence_snapshot.evidence],
                "claims": [c.model_dump() for c in evidence_snapshot.claims],
                "evidence_count": evidence_snapshot.evidence_count,
                "claim_count": evidence_snapshot.claim_count,
            },
            default=str,
        )

        content = await self._call_llm(
            system_prompt=self.SYSTEM_PROMPT,
            user_content=user_content,
            response_format={"type": "json_object"},
        )

        return self._parse_result(content, request)

    def _parse_result(self, content: str, request: InvestigationRequest) -> InvestigationResult:
        """Parse LLM content into InvestigationResult, handling JSON and validation errors."""
        # Strip markdown code fences if present
        stripped = content.strip()
        if stripped.startswith("```"):
            stripped = stripped.split("\n", 1)[-1].rsplit("```", 1)[0].strip()

        # Try parsing as JSON
        try:
            result_data = json.loads(stripped)
        except json.JSONDecodeError:
            logger.warning(
                "Synthesizer returned non-JSON content (%d chars), wrapping as summary",
                len(content),
            )
            return InvestigationResult(
                investigation_id=request.investigation_id,
                query=request.query,
                summary=content,
                depth=request.depth,
            )

        # Build result with lenient field handling — don't let validation
        # errors throw away the entire structured response
        try:
            return InvestigationResult(
                investigation_id=request.investigation_id,
                query=request.query,
                depth=request.depth,
                **result_data,
            )
        except Exception as e:
            logger.warning("Pydantic validation failed (%s), building result leniently", e)
            from ..models.results import ClaimResult, SourceResult

            return InvestigationResult(
                investigation_id=request.investigation_id,
                query=request.query,
                depth=request.depth,
                summary=result_data.get("summary", content),
                claims=[
                    ClaimResult(**c)
                    for c in result_data.get("claims", [])
                    if isinstance(c, dict) and "text" in c
                ],
                sources=[
                    SourceResult(**s)
                    for s in result_data.get("sources", [])
                    if isinstance(s, dict) and "url" in s and "title" in s
                ],
                narratives=result_data.get("narratives", []),
                timeline=result_data.get("timeline", []),
                gaps=result_data.get("gaps", []),
                follow_up_questions=result_data.get("follow_up_questions", []),
            )
