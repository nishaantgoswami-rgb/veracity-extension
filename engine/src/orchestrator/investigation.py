"""InvestigationRunner — state machine orchestrating the agent hierarchy."""
import asyncio
import logging
import uuid
from collections.abc import AsyncGenerator

from ..agents.assistant import AssistantResearcher, NextAction
from ..agents.critic import Critic
from ..agents.junior import JuniorResearcher
from ..agents.synthesizer import Synthesizer
from ..config import settings
from ..models.evidence import EvidenceStore
from ..models.inquiry import InquiryStatus, LineOfInquiry
from ..models.investigation import InvestigationPhase, InvestigationState
from ..models.request import InvestigationDepth, InvestigationRequest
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
        critic = Critic(
            model=settings.strong_model,
            registry=empty_registry,
            event_bus=event_bus,
            agent_id="critic",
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

        active_lois = sorted(lois, key=lambda loi: loi.priority)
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

        # Collect initial reports from phase 2
        all_reports = []
        for report in reports:
            if not isinstance(report, Exception):
                all_reports.append(report)

        for event in await event_bus.drain():
            yield event
        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Gather-Analyze Loop ──
        while state.gather_analyze_cycles < state.max_cycles:
            state.gather_analyze_cycles += 1

            # ── Phase 3: Analysis ──
            state.phase = InvestigationPhase.ANALYSIS
            yield {"event": "phase_start", "phase": state.phase.value}

            snapshot = await evidence_store.snapshot()
            evaluations = await assistant.evaluate_findings(
                all_reports, state.working_model, snapshot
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

            action = decision.action
            if action in (NextAction.SYNTHESIZE, NextAction.KILL_DEAD_END):
                break
            elif action == NextAction.SPAWN_INQUIRIES:
                # Spawn new LOIs and loop back to gathering
                new_lois = []
                for new_q in decision.new_inquiries:
                    new_loi = LineOfInquiry(
                        investigation_id=investigation_id,
                        question=new_q.get("question", ""),
                        context=new_q.get("context", ""),
                        priority=new_q.get("priority", 5),
                        max_tool_calls=settings.junior_tool_budget,
                    )
                    new_lois.append(new_loi)
                    lois.append(new_loi)

                for kill_id in decision.inquiries_to_kill:
                    for loi in lois:
                        if loi.id == kill_id:
                            loi.status = InquiryStatus.DEAD_END
                            yield {"event": "inquiry_killed", "id": kill_id, "reason": "dead_end"}

                # Re-gather with new LOIs
                state.phase = InvestigationPhase.GATHERING
                yield {"event": "phase_start", "phase": state.phase.value}

                new_juniors = []
                for loi in new_lois[:settings.max_parallel_juniors]:
                    loi.status = InquiryStatus.ACTIVE
                    junior = JuniorResearcher(
                        model=settings.fast_model,
                        registry=junior_registry,
                        event_bus=event_bus,
                        evidence_store=evidence_store,
                        loi=loi,
                        user_id=request.user_id,
                    )
                    new_juniors.append(junior)

                new_reports = await asyncio.gather(
                    *[j.investigate() for j in new_juniors],
                    return_exceptions=True,
                )

                all_reports = []
                for _j, report in enumerate(new_reports):
                    if isinstance(report, Exception):
                        logger.error("Junior failed: %s", report)
                    else:
                        all_reports.append(report)

                for event in await event_bus.drain():
                    yield event
                yield {"event": "phase_complete", "phase": state.phase.value}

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

        critique_result = await critic.critique(result, snapshot)

        for event in await event_bus.drain():
            yield event

        if not critique_result.passed and state.gather_analyze_cycles < state.max_cycles:
            quality = critique_result.overall_quality
            logger.info("Critique failed (quality=%.2f), proceeding anyway", quality)

        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Complete ──
        state.phase = InvestigationPhase.COMPLETE
        event_bus.close()
        yield {"event": "complete", "result": result.model_dump()}
