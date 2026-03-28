# orchestrator/investigation.py — Add phases 3-5 + gather-analyze loop

## Bead: Veracity-mol-jp56

## What to Build

Extend the EXISTING `InvestigationRunner` in `engine/src/orchestrator/investigation.py`. Replace the stub "direct synthesis" with the full gather-analyze loop (phases 3-5).

## Changes to `engine/src/orchestrator/investigation.py`

### 1. Add imports at top

```python
from ..agents.assistant import NextAction
from ..agents.critic import Critic
```

### 2. Add critic agent creation (after synthesizer creation)

```python
        critic = Critic(
            model=settings.strong_model,
            registry=empty_registry,
            event_bus=event_bus,
            agent_id="critic",
        )
```

### 3. Replace the stub phases 3-5 block

Remove the block starting with `# ── Phases 3-5: Stub` and replace with:

```python
        # ── Gather-Analyze Loop ──
        all_reports = []
        for i, report in enumerate(reports):
            if not isinstance(report, Exception):
                all_reports.append(report)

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

            if decision.action == NextAction.SYNTHESIZE:
                break
            elif decision.action == NextAction.KILL_DEAD_END:
                break
            elif decision.action == NextAction.SPAWN_INQUIRIES:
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
                for j, report in enumerate(new_reports):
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
            logger.info("Critique failed (quality=%.2f), proceeding anyway", critique_result.overall_quality)

        yield {"event": "phase_complete", "phase": state.phase.value}

        # ── Complete ──
        state.phase = InvestigationPhase.COMPLETE
        event_bus.close()
        yield {"event": "complete", "result": result.model_dump()}
```

## Notes

- The initial gathering reports from phase 2 need to be captured into `all_reports` BEFORE the loop
- Move the `all_reports` collection up to after phase 2's asyncio.gather
- Remove the old direct-synthesis stub entirely
