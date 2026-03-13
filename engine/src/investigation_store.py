"""In-memory store for active and completed investigations."""
import asyncio

from .orchestrator.types import InvestigationResult


class InvestigationStore:
    """Tracks active investigations and stores results."""

    def __init__(self):
        self._results: dict[str, InvestigationResult] = {}
        self._queues: dict[str, asyncio.Queue] = {}

    def create_queue(self, investigation_id: str) -> asyncio.Queue:
        """Create an event queue for a new investigation."""
        queue: asyncio.Queue = asyncio.Queue()
        self._queues[investigation_id] = queue
        return queue

    async def publish_event(self, investigation_id: str, event: dict | None) -> None:
        """Publish an event to an investigation's queue."""
        queue = self._queues.get(investigation_id)
        if queue:
            await queue.put(event)

    def get_queue(self, investigation_id: str) -> asyncio.Queue | None:
        """Get the event queue for an investigation (for SSE streaming)."""
        return self._queues.get(investigation_id)

    def store_result(self, investigation_id: str, result: InvestigationResult) -> None:
        """Store a completed investigation result."""
        self._results[investigation_id] = result
        # Clean up queue
        self._queues.pop(investigation_id, None)

    def get_result(self, investigation_id: str) -> InvestigationResult | None:
        """Get a completed investigation result."""
        return self._results.get(investigation_id)

    def has_investigation(self, investigation_id: str) -> bool:
        """Check if an investigation exists (active or complete)."""
        return investigation_id in self._queues or investigation_id in self._results
