# agents/synthesizer.py — Synthesizer

## Bead: Veracity-ala.9

## What to Build

Create `engine/src/agents/synthesizer.py` — produces the final InvestigationResult from an EvidenceSnapshot and WorkingModel. Uses strong model. No tools.

**Key design point**: The synthesizer is DECOUPLED from evidence gathering. It receives a frozen snapshot — not LLM message history. This means M2.5 safety refusals during search don't affect synthesis quality.

## File: `engine/src/agents/synthesizer.py`

```python
"""Synthesizer — converts evidence into structured investigation results."""
import json
import logging

from ..models.evidence import EvidenceSnapshot
from ..models.investigation import WorkingModel
from ..models.request import InvestigationRequest
from ..models.results import ClaimResult, InvestigationResult, SourceResult
from ..orchestrator.event_bus import EventBus
from ..orchestrator.tools.registry import ToolRegistry
from .base import BaseAgent

logger = logging.getLogger(__name__)
```

### System Prompt

The synthesizer's system prompt MUST include the `_OUTPUT_SCHEMA` from `engine/src/orchestrator/prompts.py`. Copy the full schema text (lines 5-81 of prompts.py). The prompt should be:

```
You are a synthesis specialist. You receive raw evidence and a working model
from an investigation team. Your job is to produce a structured JSON report.

You do NOT search or gather — that work is done. You organize, analyze, and present.

[PASTE FULL _OUTPUT_SCHEMA HERE — the schema starting with "Your final synthesis MUST be a single raw JSON object..."]

ADDITIONAL SYNTHESIS RULES:
- Your evidence comes from the evidence snapshot, not from your training data
- Cross-reference the working model's key claims against the evidence
- If the working model flags contradictions, ensure they appear in the output
- Fill every field — use empty arrays if nothing found for a category
- Write all output in the user's language
```

### synthesize() Method

```python
    async def synthesize(
        self,
        evidence_snapshot: EvidenceSnapshot,
        working_model: WorkingModel,
        request: InvestigationRequest,
    ) -> InvestigationResult:
        """Produce structured InvestigationResult from evidence + working model."""
        await self.event_bus.emit("synthesis_started", {})

        # Build user content from evidence + working model
        user_content = json.dumps({
            "query": request.query,
            "working_model": working_model.model_dump(),
            "evidence": [e.model_dump() for e in evidence_snapshot.evidence],
            "claims": [c.model_dump() for c in evidence_snapshot.claims],
            "evidence_count": evidence_snapshot.evidence_count,
            "claim_count": evidence_snapshot.claim_count,
        }, default=str)

        content = await self._call_llm(
            system_prompt=self.SYSTEM_PROMPT,
            user_content=user_content,
            response_format={"type": "json_object"},
        )

        return self._parse_result(content, request)
```

### _parse_result() Method

Reuse the `_parse_result()` logic from `engine/src/orchestrator/agent.py` (lines 222-271). Same pattern: strip markdown fences, try JSON parse, build InvestigationResult with lenient field handling.

## Notes

- Import and use the _OUTPUT_SCHEMA from prompts.py (don't duplicate it)
- The synthesizer gets an empty ToolRegistry (no tools)
- investigation_id comes from the request
- If JSON parsing fails, wrap prose as summary (same fallback as agent.py)
