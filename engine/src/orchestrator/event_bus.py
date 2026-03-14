"""EventBus for cross-agent event collection and SSE streaming."""
import asyncio
import logging
from collections.abc import AsyncGenerator
from datetime import UTC, datetime

logger = logging.getLogger(__name__)


class EventBus:
    """Collects events from all agents for SSE streaming to client.

    Multiple agents emit events concurrently. The InvestigationRunner
    reads events via subscribe() to yield as SSE.

    Usage:
        bus = EventBus()
        # Agents emit:
        await bus.emit("evidence_found", {"url": "...", "title": "..."})
        # Runner consumes:
        async for event in bus.subscribe():
            yield event
    """

    def __init__(self):
        self._queue: asyncio.Queue[dict] = asyncio.Queue()
        self._closed = False

    async def emit(self, event_type: str, data: dict | None = None) -> None:
        """Emit an event. Safe to call from any agent/coroutine."""
        if self._closed:
            return
        event = {
            "event": event_type,
            "timestamp": datetime.now(UTC).isoformat(),
            **(data or {}),
        }
        await self._queue.put(event)

    async def subscribe(self) -> AsyncGenerator[dict, None]:
        """Yield events as they arrive. Stops when bus is closed and drained."""
        while True:
            try:
                event = await asyncio.wait_for(self._queue.get(), timeout=0.5)
                yield event
            except TimeoutError:
                if self._closed and self._queue.empty():
                    return
                continue

    async def drain(self) -> list[dict]:
        """Return all currently queued events without blocking."""
        events = []
        while not self._queue.empty():
            try:
                events.append(self._queue.get_nowait())
            except asyncio.QueueEmpty:
                break
        return events

    def close(self) -> None:
        """Signal that no more events will be emitted."""
        self._closed = True

    @property
    def is_closed(self) -> bool:
        return self._closed
