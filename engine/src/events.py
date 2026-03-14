"""SSE event types for investigation progress streaming."""
import json
from enum import StrEnum

from pydantic import BaseModel


class SSEEventType(StrEnum):
    PHASE_START = "phase_start"
    PHASE_COMPLETE = "phase_complete"
    TOOL_CALL = "tool_call"
    TOOL_RESULT = "tool_result"
    SOURCES_FOUND = "sources_found"
    CLAIMS_EXTRACTED = "claims_extracted"
    ANALYSIS_UPDATE = "analysis_update"
    SYNTHESIS_COMPLETE = "synthesis_complete"
    COMPLETE = "complete"
    ERROR = "error"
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


class SSEEvent(BaseModel):
    """A single SSE event to send to the client."""
    event: SSEEventType
    data: dict

    def to_sse(self) -> str:
        """Format as SSE wire protocol."""
        return f"event: {self.event.value}\ndata: {json.dumps(self.data)}\n\n"


def orchestrator_event_to_sse(event: dict) -> SSEEvent:
    """Convert an orchestrator event dict to an SSE event."""
    event_type = event.get("event", "")

    if event_type == "phase_start":
        return SSEEvent(event=SSEEventType.PHASE_START, data={"phase": event.get("phase", "")})

    elif event_type == "phase_complete":
        return SSEEvent(event=SSEEventType.PHASE_COMPLETE, data={"phase": event.get("phase", "")})

    elif event_type == "tool_call":
        return SSEEvent(event=SSEEventType.TOOL_CALL, data={
            "tool": event.get("tool", ""),
            "input": event.get("input", {}),
        })

    elif event_type == "tool_result":
        tool = event.get("tool", "")
        output = event.get("output", {})

        # Detect specific tool results for higher-level events
        if tool == "search_web" and "results" in output:
            return SSEEvent(event=SSEEventType.SOURCES_FOUND, data={
                "count": len(output["results"]),
                "sources": output["results"][:5],  # send first 5 for preview
            })
        elif tool == "extract_claims" and "claims" in output:
            return SSEEvent(event=SSEEventType.CLAIMS_EXTRACTED, data={
                "count": len(output["claims"]),
                "claims": output["claims"][:5],
            })
        else:
            return SSEEvent(event=SSEEventType.TOOL_RESULT, data={
                "tool": tool,
                "summary": _summarize_output(output),
            })

    elif event_type == "complete":
        return SSEEvent(event=SSEEventType.COMPLETE, data=event.get("result", {}))

    elif event_type == "error":
        return SSEEvent(
            event=SSEEventType.ERROR,
            data={"message": event.get("message", "Unknown error")},
        )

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

    else:
        return SSEEvent(event=SSEEventType.ANALYSIS_UPDATE, data=event)


def _summarize_output(output: dict) -> str:
    """Create a brief summary of tool output for the client."""
    if "error" in output:
        return f"Error: {output['error']}"
    if "success" in output:
        return "Success" if output["success"] else f"Failed: {output.get('message', '')}"
    if "results" in output:
        return f"Got {len(output['results'])} results"
    if "claims" in output:
        return f"Extracted {len(output['claims'])} claims"
    return "Processed"
