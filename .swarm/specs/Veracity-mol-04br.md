# orchestrator/investigation.py — InvestigationRunner phases 0-2

## Bead: Veracity-mol-04br

## What to Build

Create `engine/src/orchestrator/investigation.py` with the InvestigationRunner class. Implement phases 0 (Understanding), 1 (Planning), and 2 (Gathering). Stub phases 3-5 as a direct pass-through to synthesis.

## File: `engine/src/orchestrator/investigation.py`

```python
"""InvestigationRunner — state machine orchestrating the agent hierarchy."""
import asyncio
import logging
import uuid
from collections.abc import AsyncGenerator

from ..agents.assistant import AssistantResearcher
from ..agents.junior import JuniorResearcher
from ..agents.synthesizer import Synthesizer
from ..config import settings
from ..models.evidence import EvidenceStore
from ..models.inquiry import InquiryStatus, LineOfInquiry
from ..models.investigation import InvestigationPhase, InvestigationState
from ..models.request import InvestigationDepth, InvestigationRequest
from ..models.results import InvestigationResult
from .event_bus import EventBus
from .tools.registry import ToolRegistry, create_default_registry

logger = logging.getLogger(__name__)


DEPTH_BUDGETS = {
    InvestigationDepth.QUICK_CHECK: 10,
    InvestigationDepth.INVESTIGATION: 40,
    InvestigationDepth.DEEP: 120,
}


class InvestigationRunner:
    """State machine that runs the investigation lifecycle.

    NOT an LLM — pure Python control flow wiring agents.
    Replaces InvestigationOrchestrator from agent.py.
    """

    def __init__(self):
        pass

    async def run(
        self, request: InvestigationRequest
    ) -> AsyncGenerator[dict, None]:
        """Run investigation lifecycle, yielding SSE events."""
        investigation_id = request.investigation_id or str(uuid.uuid4())
        event_bus = EventBus()
        evidence_store = EvidenceStore(investigation_id)

        # Create registries
        search_lang = (request.language or "en").split("-")[0]
        junior_registry = create_default_registry(language=search_lang, model="")
        empty_registry = ToolRegistry()

        # Create agents
        assistant = AssistantResearcher(
            model=settings.strong_model,
            registry=empty_registry,
            event_bus=event_bus,
            agent_id="assistant",
        )
        synthesizer = Synthesizer(
            model=settings.strong_model,
            registry=empty_registry,
            event_bus=event_bus,
            agent_id="synthesizer",
        )

        state = InvestigationState(
            id=investigation_id,
            query=request.query,
            max_tool_calls=DEPTH_BUDGETS.get(request.depth, 40),
            max_cycles=settings.max_gather_cycles,
        )

        # ── Phase 0: Understanding ──
        state.phase = InvestigationPhase.UNDERSTANDING
        yield {"event": "phase_start", "phase": state.phase.value}

        query_type, strategy = await assistant.classify_query(request.query)
        state.query_type = query_type

        for event in await event_bus.drain():
            yield event
        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Phase 1: Planning ──
        state.phase = InvestigationPhase.PLANNING
        yield {"event": "phase_start", "phase": state.phase.value}

        lois = await assistant.plan(request.query, query_type, strategy)
        for loi in lois:
            loi.investigation_id = investigation_id

        for event in await event_bus.drain():
            yield event
        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Phase 2: Gathering ──
        state.phase = InvestigationPhase.GATHERING
        yield {"event": "phase_start", "phase": state.phase.value}

        active_lois = sorted(lois, key=lambda l: l.priority)
        active_lois = active_lois[:settings.max_parallel_juniors]

        juniors = []
        for loi in active_lois:
            loi.status = InquiryStatus.ACTIVE
            junior = JuniorResearcher(
                model=settings.fast_model,
                registry=junior_registry,
                event_bus=event_bus,
                evidence_store=evidence_store,
                loi=loi,
                user_id=request.user_id,
            )
            juniors.append(junior)

        reports = await asyncio.gather(
            *[j.investigate() for j in juniors],
            return_exceptions=True,
        )

        for i, report in enumerate(reports):
            if isinstance(report, Exception):
                logger.error("Junior failed: %s", report)
                active_lois[i].status = InquiryStatus.DEAD_END
            else:
                active_lois[i].status = InquiryStatus.COMPLETE

        for event in await event_bus.drain():
            yield event
        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Phases 3-5: Stub — direct synthesis ──
        # (Analysis, critique, and gather-analyze loop added in next bead)
        state.phase = InvestigationPhase.SYNTHESIS
        yield {"event": "phase_start", "phase": state.phase.value}

        snapshot = await evidence_store.snapshot()
        result = await synthesizer.synthesize(snapshot, state.working_model, request)
        result.investigation_id = investigation_id

        for event in await event_bus.drain():
            yield event
        yield {"event": "phase_complete", "phase": state.phase.value}

        state.phase = InvestigationPhase.COMPLETE
        event_bus.close()
        yield {"event": "complete", "result": result.model_dump()}
```

## Notes

- This is a working skeleton — phases 0-2 + direct synthesis
- Phases 3 (analysis) and 5 (critique) are added in the next bead (runner-loop)
- The `run()` method yields same event format as v1's `investigate()` for compatibility
