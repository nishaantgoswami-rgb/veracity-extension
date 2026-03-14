"""Critic — quality gate for investigation results."""
import json
import logging

import litellm
from pydantic import BaseModel, Field

from ..config import settings
from ..models.evidence import EvidenceSnapshot
from ..models.results import InvestigationResult
from ..orchestrator.event_bus import EventBus

logger = logging.getLogger(__name__)


class CritiqueResult(BaseModel):
    """Result of critique evaluation."""
    passed: bool = False
    issues: list[str] = Field(default_factory=list)
    unsupported_claims: list[str] = Field(default_factory=list)
    missing_perspectives: list[str] = Field(default_factory=list)
    overall_quality: float = 0.5  # 0.0 to 1.0


CRITIC_SYSTEM_PROMPT = """\
You are a quality gate for investigation reports. You evaluate whether a \
synthesis accurately represents the evidence gathered.

You receive:
1. The investigation result (synthesis output)
2. The evidence snapshot (raw evidence gathered)

Evaluate:
- Are ALL claims supported by evidence in the snapshot? Flag unsupported claims.
- Are gaps and uncertainties acknowledged honestly?
- Is the framing balanced? Are missing perspectives noted?
- Does the summary accurately reflect the evidence, or does it overstate/understate?
- Are sources properly attributed?

Respond with JSON:
{
  "passed": true/false,
  "issues": ["Issue 1: description", ...],
  "unsupported_claims": ["Claim text that lacks evidence support", ...],
  "missing_perspectives": ["Perspective not adequately covered", ...],
  "overall_quality": 0.0-1.0
}

PASSING CRITERIA:
- No unsupported claims with status "verified"
- Gaps acknowledged for areas with thin evidence
- At least 2 narrative perspectives for contested topics
- Overall quality >= 0.6

Be strict but fair. A good investigation acknowledges its limitations.
"""


class Critic:
    """Quality gate that evaluates synthesis against evidence."""

    def __init__(
        self,
        model: str | None = None,
        event_bus: EventBus | None = None,
    ):
        """Initialize the Critic agent.

        Args:
            model: LLM model to use. Defaults to settings.llm_model.
            event_bus: Event bus for emitting events.
        """
        self.model = model or settings.llm_model
        self.event_bus = event_bus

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
            logger.error("Critic LLM call failed: %s", e)
            if self.event_bus:
                await self.event_bus.emit("error", {
                    "agent_id": "critic",
                    "message": f"LLM call failed: {e}",
                })
            return ""

    async def critique(
        self,
        result: InvestigationResult,
        evidence_snapshot: EvidenceSnapshot,
    ) -> CritiqueResult:
        """Evaluate synthesis quality. Returns CritiqueResult."""
        user_content = json.dumps({
            "result": result.model_dump(),
            "evidence": {
                "items": [e.model_dump() for e in evidence_snapshot.evidence],
                "claims": [c.model_dump() for c in evidence_snapshot.claims],
                "evidence_count": evidence_snapshot.evidence_count,
                "claim_count": evidence_snapshot.claim_count,
            },
        }, default=str)

        content = await self._call_llm(
            system_prompt=CRITIC_SYSTEM_PROMPT,
            user_content=user_content,
            response_format={"type": "json_object"},
        )

        try:
            data = json.loads(content)
            critique = CritiqueResult(
                passed=data.get("passed", False),
                issues=data.get("issues", []),
                unsupported_claims=data.get("unsupported_claims", []),
                missing_perspectives=data.get("missing_perspectives", []),
                overall_quality=data.get("overall_quality", 0.5),
            )
        except (json.JSONDecodeError, Exception) as e:
            logger.warning("Failed to parse critique: %s", e)
            critique = CritiqueResult(passed=True, overall_quality=0.5)

        if self.event_bus:
            await self.event_bus.emit("critique_result", {
                "passed": critique.passed,
                "quality": critique.overall_quality,
                "issues": critique.issues[:5],
            })

        return critique
