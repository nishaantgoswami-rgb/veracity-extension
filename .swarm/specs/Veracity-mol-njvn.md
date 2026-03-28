# events.py — Add v2 SSE event types

## Bead: Veracity-mol-njvn

## What to Build

Extend `engine/src/events.py`. Add 11 new enum values and 11 new elif branches.

## Add to `SSEEventType` enum in `engine/src/events.py`

After the existing values (PHASE_START through ERROR), add:

```python
    # v2 investigation events
    QUERY_CLASSIFIED = "query_classified"
    INQUIRY_PLANNED = "inquiry_planned"
    INQUIRY_STARTED = "inquiry_started"
    EVIDENCE_FOUND = "evidence_found"
    INQUIRY_COMPLETE = "inquiry_complete"
    INQUIRY_KILLED = "inquiry_killed"
    EVALUATION_COMPLETE = "evaluation_complete"
    CONTRADICTION_DETECTED = "contradiction_detected"
    WORKING_MODEL_UPDATED = "working_model_updated"
    SYNTHESIS_STARTED = "synthesis_started"
    CRITIQUE_RESULT = "critique_result"
```

## Add to `orchestrator_event_to_sse()` function

Add elif branches for each new event type. Each maps directly:

```python
    elif event_type == "query_classified":
        return SSEEvent(event=SSEEventType.QUERY_CLASSIFIED, data={
            "type": event.get("type", ""),
            "strategy": event.get("strategy", {}),
        })
    elif event_type == "inquiry_planned":
        return SSEEvent(event=SSEEventType.INQUIRY_PLANNED, data={
            "id": event.get("id", ""),
            "question": event.get("question", ""),
            "priority": event.get("priority", 5),
            "hypothesis": event.get("hypothesis", ""),
        })
    elif event_type == "inquiry_started":
        return SSEEvent(event=SSEEventType.INQUIRY_STARTED, data={
            "id": event.get("id", ""),
            "question": event.get("question", ""),
            "agent_id": event.get("agent_id", ""),
        })
    elif event_type == "evidence_found":
        return SSEEvent(event=SSEEventType.EVIDENCE_FOUND, data={
            "id": event.get("id", ""),
            "source_url": event.get("source_url", ""),
            "title": event.get("title", ""),
            "excerpt": event.get("excerpt", ""),
            "loi_id": event.get("loi_id", ""),
        })
    elif event_type == "inquiry_complete":
        return SSEEvent(event=SSEEventType.INQUIRY_COMPLETE, data={
            "id": event.get("id", ""),
            "evidence_count": event.get("evidence_count", 0),
            "claim_count": event.get("claim_count", 0),
            "key_findings": event.get("key_findings", []),
        })
    elif event_type == "inquiry_killed":
        return SSEEvent(event=SSEEventType.INQUIRY_KILLED, data={
            "id": event.get("id", ""),
            "reason": event.get("reason", ""),
        })
    elif event_type == "evaluation_complete":
        return SSEEvent(event=SSEEventType.EVALUATION_COMPLETE, data={
            "loi_id": event.get("loi_id", ""),
            "advanced": event.get("advanced", False),
            "recommendation": event.get("recommendation", ""),
            "confidence_delta": event.get("confidence_delta", 0),
        })
    elif event_type == "contradiction_detected":
        return SSEEvent(event=SSEEventType.CONTRADICTION_DETECTED, data={
            "evidence_1": event.get("evidence_1", ""),
            "evidence_2": event.get("evidence_2", ""),
            "description": event.get("description", ""),
        })
    elif event_type == "working_model_updated":
        return SSEEvent(event=SSEEventType.WORKING_MODEL_UPDATED, data={
            "confidence": event.get("confidence", 0),
            "stability": event.get("stability", ""),
            "iteration": event.get("iteration", 0),
            "key_claims_count": event.get("key_claims_count", 0),
        })
    elif event_type == "synthesis_started":
        return SSEEvent(event=SSEEventType.SYNTHESIS_STARTED, data={})
    elif event_type == "critique_result":
        return SSEEvent(event=SSEEventType.CRITIQUE_RESULT, data={
            "passed": event.get("passed", False),
            "quality": event.get("quality", 0),
            "issues": event.get("issues", []),
        })
```

## Do NOT remove any existing event handling
