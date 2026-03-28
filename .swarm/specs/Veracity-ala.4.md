# orchestrator/event_bus.py — EventBus

## Bead: Veracity-ala.4

## What to Build

Create `engine/src/orchestrator/event_bus.py` — a lightweight event bus for cross-agent event collection.

## File: `engine/src/orchestrator/event_bus.py`

```python
"""EventBus for cross-agent event collection and SSE streaming."""
import asyncio
import logging
from collections.abc import AsyncGenerator
from datetime import datetime, timezone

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
            "timestamp": datetime.now(timezone.utc).isoformat(),
            **(data or {}),
        }
        await self._queue.put(event)

    async def subscribe(self) -> AsyncGenerator[dict, None]:
        """Yield events as they arrive. Stops when bus is closed and drained."""
        while True:
            try:
                event = await asyncio.wait_for(self._queue.get(), timeout=0.5)
                yield event
            except asyncio.TimeoutError:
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
```

## Notes

- The EventBus is created per investigation, not globally.
- `subscribe()` uses a 0.5s timeout to check for close signal — this prevents blocking forever if agents finish before runner checks.
- Thread-safety comes from asyncio.Queue which is coroutine-safe.
- The `drain()` method is useful for testing and for the runner to collect batched events.
