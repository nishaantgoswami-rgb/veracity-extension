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
