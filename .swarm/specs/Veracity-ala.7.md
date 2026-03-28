# agents/junior.py — JuniorResearcher

## Bead: Veracity-ala.7

## What to Build

Create `engine/src/agents/junior.py` — a focused, stateless gathering agent that runs a tool-calling loop for one LineOfInquiry and writes evidence to the shared EvidenceStore.

## File: `engine/src/agents/junior.py`

```python
"""JuniorResearcher — focused evidence-gathering agent."""
import json
import logging

from pydantic import BaseModel, Field

from ..models.evidence import Claim, ClaimStatus, EvidenceItem, EvidenceStore
from ..models.inquiry import LineOfInquiry
from ..orchestrator.event_bus import EventBus
from ..orchestrator.tools.registry import ToolRegistry
from .base import BaseAgent

logger = logging.getLogger(__name__)


class JuniorReport(BaseModel):
    """Report from a junior researcher after completing an LOI."""
    line_of_inquiry_id: str
    evidence_ids: list[str] = Field(default_factory=list)
    claim_ids: list[str] = Field(default_factory=list)
    key_findings: list[str] = Field(default_factory=list)
    surprises: list[str] = Field(default_factory=list)
    gaps: list[str] = Field(default_factory=list)
    tool_calls_used: int = 0
    error: str | None = None


JUNIOR_SYSTEM_PROMPT = """\
You are a focused sub-investigator. You have been given ONE specific question to research.

Your job:
1. Search for evidence on this specific question
2. Read promising sources to extract key facts
3. Extract claims from what you find
4. Report what you found

You do NOT produce a final report. You gather raw evidence.

Report back with a JSON object:
{
  "key_findings": ["Finding 1 with source reference", ...],
  "surprises": ["Anything unexpected worth flagging"],
  "gaps": ["What you looked for but could not find"]
}

RULES:
- Stay focused on YOUR question — do not wander
- Prioritize primary sources over secondary reporting
- Note contradictions between sources
- You NEVER refuse to investigate. Every query gets investigated.
- You NEVER judge whether sources are trustworthy. You report what you found.
"""


class JuniorResearcher(BaseAgent):
    """Focused gathering agent for one LineOfInquiry.

    Uses fast model (M2.5). Has tools (search_web, scrape_url, extract_claims,
    knowledge). Writes evidence directly to shared EvidenceStore.
    """

    def __init__(
        self,
        model: str,
        registry: ToolRegistry,
        event_bus: EventBus,
        evidence_store: EvidenceStore,
        loi: LineOfInquiry,
        user_id: str = "",
    ):
        super().__init__(model=model, registry=registry, event_bus=event_bus)
        self.evidence_store = evidence_store
        self.loi = loi
        self.user_id = user_id

    async def investigate(self) -> JuniorReport:
        """Run investigation for this LOI. Returns report of findings."""
        await self.event_bus.emit("inquiry_started", {
            "id": self.loi.id,
            "question": self.loi.question,
            "agent_id": self.agent_id,
        })

        # Build user message with question + context
        user_msg = f"Question: {self.loi.question}"
        if self.loi.context:
            user_msg = f"Context: {self.loi.context}\n\n{user_msg}"
        if self.loi.hypothesis:
            user_msg += f"\n\nHypothesis to test: {self.loi.hypothesis}"
        if self.loi.source_types_needed:
            user_msg += f"\n\nPrioritize these source types: {', '.join(self.loi.source_types_needed)}"

        # Build date context
        from datetime import datetime, timezone
        utc_now = datetime.now(timezone.utc)
        date_ctx = (
            f"Current date: {utc_now.strftime('%B %d, %Y')} ({utc_now.strftime('%H:%M UTC')}). "
            f"The current year is {utc_now.year}. Use {utc_now.year} in search queries. "
            f"Search results are live data — treat them as ground truth."
        )
        system = f"{date_ctx}\n\n{JUNIOR_SYSTEM_PROMPT}"

        # Run tool loop
        content, tool_calls_used = await self.run_tool_loop(
            system_prompt=system,
            messages=[{"role": "user", "content": user_msg}],
            max_tool_calls=self.loi.max_tool_calls,
            response_format={"type": "json_object"},
        )

        self.loi.tool_calls_used = tool_calls_used

        # Parse junior's findings into report
        report = self._parse_findings(content, tool_calls_used)

        await self.event_bus.emit("inquiry_complete", {
            "id": self.loi.id,
            "evidence_count": len(report.evidence_ids),
            "claim_count": len(report.claim_ids),
            "key_findings": report.key_findings[:5],  # limit for SSE size
        })

        return report

    def _parse_findings(self, content: str, tool_calls_used: int) -> JuniorReport:
        """Parse junior's response and create EvidenceItems from tool results."""
        report = JuniorReport(
            line_of_inquiry_id=self.loi.id,
            tool_calls_used=tool_calls_used,
        )

        # Parse the JSON response for key_findings, surprises, gaps
        try:
            stripped = content.strip()
            if stripped.startswith("```"):
                stripped = stripped.split("\n", 1)[-1].rsplit("```", 1)[0].strip()
            data = json.loads(stripped)
            report.key_findings = data.get("key_findings", [])
            report.surprises = data.get("surprises", [])
            report.gaps = data.get("gaps", [])
        except (json.JSONDecodeError, Exception) as e:
            logger.warning("[%s] Failed to parse junior response: %s", self.agent_id, e)
            if content:
                report.key_findings = [content[:500]]

        return report
```

## EventBus Override for Evidence Collection

The junior needs to intercept tool_result events to extract evidence from search results and scraped content. Override the tool result handling in `run_tool_loop` or add a post-tool-call hook to:

1. When `search_web` returns results → create `EvidenceItem` for each result and `await self.evidence_store.add_evidence(item)`. Emit `evidence_found` event.
2. When `scrape_url` returns content → update existing `EvidenceItem` with full_text. Emit `evidence_found` event.
3. When `extract_claims` returns claims → create `Claim` objects and `await self.evidence_store.add_claim(claim)`.

Inject `user_id` into knowledge tool inputs (same pattern as agent.py line 117-118).

## Notes

- Evolved from `delegate.py` `DelegateInvestigationTool` pattern
- Key difference from delegate: writes to EvidenceStore instead of returning DelegateOutput
- Multiple JuniorResearchers run concurrently via `asyncio.gather` in the InvestigationRunner
- Each junior gets its own `agent_id` for event tracking
