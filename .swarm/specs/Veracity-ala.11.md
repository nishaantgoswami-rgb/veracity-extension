# orchestrator/investigation.py — InvestigationRunner State Machine

## Bead: Veracity-ala.11

## What to Build

Create `engine/src/orchestrator/investigation.py` — the central state machine that wires all agents and phases together. This is NOT an LLM — it is Python control flow.

## File: `engine/src/orchestrator/investigation.py`

```python
"""InvestigationRunner — state machine orchestrating the agent hierarchy."""
import asyncio
import logging
import uuid
from collections.abc import AsyncGenerator

from ..agents.assistant import AssistantResearcher, NextAction
from ..agents.base import BaseAgent
from ..agents.critic import Critic
from ..agents.junior import JuniorResearcher
from ..agents.synthesizer import Synthesizer
from ..config import settings
from ..models.evidence import EvidenceStore
from ..models.inquiry import InquiryStatus, LineOfInquiry
from ..models.investigation import InvestigationPhase, InvestigationState, WorkingModel
from ..models.request import InvestigationRequest
from ..models.results import InvestigationResult
from .event_bus import EventBus
from ..orchestrator.tools.registry import ToolRegistry, create_default_registry

logger = logging.getLogger(__name__)


class InvestigationRunner:
    """State machine that runs the investigation lifecycle.

    Replaces InvestigationOrchestrator from agent.py.
    NOT an LLM — pure Python control flow wiring agents.
    """

    def __init__(self):
        pass  # Stateless — all state is per-investigation

    async def run(
        self, request: InvestigationRequest
    ) -> AsyncGenerator[dict, None]:
        """Run full investigation lifecycle, yielding SSE events.

        Phases:
          0. Understanding — classify query
          1. Planning — decompose into LOIs
          2. Gathering — parallel juniors
          3. Analysis — evaluate, decide next action
          4. Synthesis — evidence → result
          5. Critique — quality gate
        """
        investigation_id = request.investigation_id or str(uuid.uuid4())
        event_bus = EventBus()
        evidence_store = EvidenceStore(investigation_id)

        # Create registries
        search_lang = (request.language or "en").split("-")[0]
        junior_registry = create_default_registry(
            language=search_lang, model=""  # no delegate tool for juniors
        )
        # Empty registry for thinking-only agents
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
        critic = Critic(
            model=settings.strong_model,
            registry=empty_registry,
            event_bus=event_bus,
            agent_id="critic",
        )

        state = InvestigationState(
            id=investigation_id,
            query=request.query,
            max_tool_calls=_depth_budget(request.depth),
            max_cycles=settings.max_gather_cycles,
        )

        # ── Phase 0: Understanding ──
        state.phase = InvestigationPhase.UNDERSTANDING
        yield {"event": "phase_start", "phase": state.phase.value}

        query_type, strategy = await assistant.classify_query(request.query)
        state.query_type = query_type

        # Drain events from bus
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

        # ── Gather-Analyze Loop ──
        result = None
        while state.gather_analyze_cycles < state.max_cycles:
            state.gather_analyze_cycles += 1

            # ── Phase 2: Gathering ──
            state.phase = InvestigationPhase.GATHERING
            yield {"event": "phase_start", "phase": state.phase.value}

            active_lois = [
                loi for loi in lois
                if loi.status in (InquiryStatus.PLANNED, InquiryStatus.ACTIVE)
            ]

            # Limit parallel juniors
            active_lois = sorted(active_lois, key=lambda l: l.priority)
            active_lois = active_lois[:settings.max_parallel_juniors]

            # Spawn juniors in parallel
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

            # Run all juniors concurrently
            reports = await asyncio.gather(
                *[j.investigate() for j in juniors],
                return_exceptions=True,
            )

            # Process reports, handle exceptions
            valid_reports = []
            for i, report in enumerate(reports):
                if isinstance(report, Exception):
                    logger.error("Junior failed: %s", report)
                    active_lois[i].status = InquiryStatus.DEAD_END
                else:
                    active_lois[i].status = InquiryStatus.COMPLETE
                    valid_reports.append(report)

            for event in await event_bus.drain():
                yield event

            yield {"event": "phase_complete", "phase": state.phase.value}

            # ── Phase 3: Analysis ──
            state.phase = InvestigationPhase.ANALYSIS
            yield {"event": "phase_start", "phase": state.phase.value}

            snapshot = await evidence_store.snapshot()

            evaluations = await assistant.evaluate_findings(
                valid_reports, state.working_model, snapshot
            )

            state.working_model = await assistant.update_working_model(
                state.working_model, evaluations, snapshot
            )

            decision = await assistant.decide_next_action(
                state.working_model, evaluations
            )

            for event in await event_bus.drain():
                yield event

            yield {"event": "phase_complete", "phase": state.phase.value}

            # Handle decision
            if decision.action == NextAction.SYNTHESIZE:
                break
            elif decision.action == NextAction.SPAWN_INQUIRIES:
                for new_q in decision.new_inquiries:
                    new_loi = LineOfInquiry(
                        investigation_id=investigation_id,
                        question=new_q.get("question", ""),
                        context=new_q.get("context", ""),
                        priority=new_q.get("priority", 5),
                        max_tool_calls=settings.junior_tool_budget,
                    )
                    lois.append(new_loi)
                # Kill dead ends
                for kill_id in decision.inquiries_to_kill:
                    for loi in lois:
                        if loi.id == kill_id:
                            loi.status = InquiryStatus.DEAD_END
                            yield {"event": "inquiry_killed", "id": kill_id, "reason": "dead_end"}
            elif decision.action == NextAction.KILL_DEAD_END:
                break  # Nothing more to gather

        # ── Phase 4: Synthesis ──
        state.phase = InvestigationPhase.SYNTHESIS
        yield {"event": "phase_start", "phase": state.phase.value}

        snapshot = await evidence_store.snapshot()
        result = await synthesizer.synthesize(snapshot, state.working_model, request)
        result.investigation_id = investigation_id

        for event in await event_bus.drain():
            yield event

        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Phase 5: Critique ──
        state.phase = InvestigationPhase.CRITIQUE
        yield {"event": "phase_start", "phase": state.phase.value}

        critique = await critic.critique(result, snapshot)

        for event in await event_bus.drain():
            yield event

        if not critique.passed and state.gather_analyze_cycles < state.max_cycles:
            # Critique failed — could loop back to gathering
            # For v1, just log and proceed
            logger.info("Critique failed (quality=%.2f), proceeding anyway", critique.overall_quality)

        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Complete ──
        state.phase = InvestigationPhase.COMPLETE
        event_bus.close()
        yield {"event": "complete", "result": result.model_dump()}


def _depth_budget(depth) -> int:
    """Map investigation depth to total tool budget."""
    from ..models.request import InvestigationDepth
    return {
        InvestigationDepth.QUICK_CHECK: 10,
        InvestigationDepth.INVESTIGATION: 40,
        InvestigationDepth.DEEP: 120,
    }.get(depth, 40)
```

## Key Design Decisions

1. **Pure state machine** — no LLM calls. All intelligence is in the agents.
2. **EventBus drain pattern** — after each agent call, drain the bus and yield events. This keeps SSE flowing.
3. **Gather-analyze loop** — up to `max_gather_cycles` iterations. Decision drives the loop.
4. **Exception handling in asyncio.gather** — `return_exceptions=True` so one junior failure doesn't kill all.
5. **Budget increases vs v1** — quick_check 5→10, investigation 30→40, deep 100→120 (spread across juniors).

## API Compatibility

The `run()` method yields the same event dict format as v1's `InvestigationOrchestrator.investigate()`:
- `{"event": "phase_start", "phase": "..."}`
- `{"event": "tool_call", "tool": "...", "input": {...}}`
- `{"event": "complete", "result": {...}}`

Plus new v2 events (query_classified, inquiry_planned, etc.) which the integration task (.12) will add to the SSE mapper.
