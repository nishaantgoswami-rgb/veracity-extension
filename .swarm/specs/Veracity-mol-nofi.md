# agents/assistant.py — Add evaluate + decide + update methods

## Bead: Veracity-mol-nofi

## What to Build

Add THREE methods to the EXISTING `AssistantResearcher` class in `engine/src/agents/assistant.py`. The class already has `classify_query()` and `plan()` from a prior bead.

## Add to class `AssistantResearcher` in `engine/src/agents/assistant.py`

You also need to add this import at the top of the file:
```python
from .junior import JuniorReport
```

### Method 1: evaluate_findings

```python
    async def evaluate_findings(
        self,
        reports: list[JuniorReport],
        working_model: WorkingModel,
        evidence_snapshot: EvidenceSnapshot,
    ) -> list[InquiryEvaluation]:
        """Phase 3: Evaluate each junior's report. 1 LLM call."""
        prompt = (
            "Evaluate the findings from junior researchers.\n\n"
            f"Current working model summary: {working_model.summary}\n"
            f"Confidence: {working_model.confidence}\n"
            f"Evidence: {evidence_snapshot.evidence_count} items, "
            f"{evidence_snapshot.claim_count} claims\n\n"
            "Respond with JSON:\n"
            '{"evaluations": [\n'
            '  {"loi_id": "...", "advanced_understanding": true/false, '
            '"key_findings": [...], "gaps_remaining": [...], '
            '"confidence_delta": -1.0 to 1.0, '
            '"recommendation": "sufficient|investigate_further|new_angle|dead_end", '
            '"spawn_new_inquiries": ["new question", ...]}\n'
            "]}\n"
        )

        content = await self._call_llm(
            system_prompt=prompt,
            user_content=json.dumps({"reports": [r.model_dump() for r in reports]}),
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
```

### Method 2: update_working_model

```python
    async def update_working_model(
        self,
        working_model: WorkingModel,
        evaluations: list[InquiryEvaluation],
        evidence_snapshot: EvidenceSnapshot,
    ) -> WorkingModel:
        """Update working model based on evaluations. 1 LLM call."""
        prompt = (
            "Update the working model based on new evaluation results.\n\n"
            "Respond with JSON:\n"
            '{"summary": "...", "confidence": 0.0-1.0, '
            '"stability": "shifting|stabilizing|stable", '
            '"key_claims": [...], "open_questions": [...]}\n'
        )

        content = await self._call_llm(
            system_prompt=prompt,
            user_content=json.dumps({
                "current_model": working_model.model_dump(),
                "evaluations": [e.model_dump() for e in evaluations],
                "evidence_count": evidence_snapshot.evidence_count,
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
```

### Method 3: decide_next_action

```python
    async def decide_next_action(
        self,
        working_model: WorkingModel,
        evaluations: list[InquiryEvaluation],
    ) -> AssistantDecision:
        """Decide whether to synthesize, spawn more LOIs, or stop. 1 LLM call."""
        prompt = (
            "Decide next action based on working model and evaluations:\n"
            "- synthesize: enough evidence, ready for synthesis\n"
            "- spawn_inquiries: need new angles (provide questions)\n"
            "- investigate_further: existing LOIs need more depth\n"
            "- kill_dead_end: all avenues exhausted\n\n"
            "Respond with JSON:\n"
            '{"action": "synthesize|spawn_inquiries|investigate_further|kill_dead_end", '
            '"new_inquiries": [{"question": "...", "context": "...", "priority": 5}], '
            '"inquiries_to_kill": ["loi_id"], '
            '"reasoning": "why"}\n'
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
