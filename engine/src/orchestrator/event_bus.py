"""Simple async event bus for agent event streaming."""
from collections import defaultdict
from collections.abc import Awaitable, Callable
from typing import Any

EventHandler = Callable[[dict[str, Any]], Awaitable[None]]


class EventBus:
    """Simple async pub/sub event bus for agent events.

    Allows subscribers to register handlers for specific event types.
    Emits events to all registered handlers asynchronously.
    """

    def __init__(self):
        self._handlers: dict[str, list[EventHandler]] = defaultdict(list)

    def on(self, event_type: str, handler: EventHandler) -> None:
        """Register a handler for a specific event type.

        Args:
            event_type: The event type to listen for (e.g., "tool_call", "error")
            handler: Async function to call when event is emitted
        """
        self._handlers[event_type].append(handler)

    def off(self, event_type: str, handler: EventHandler) -> None:
        """Unregister a handler.

        Args:
            event_type: The event type
            handler: The handler to remove
        """
        if handler in self._handlers[event_type]:
            self._handlers[event_type].remove(handler)

    async def emit(self, event_type: str, data: dict[str, Any]) -> None:
        """Emit an event to all registered handlers.

        Args:
            event_type: The event type
            data: Event payload
        """
        handlers = self._handlers.get(event_type, [])
        for handler in handlers:
            try:
                await handler(data)
            except Exception as e:
                # Log but don't fail other handlers
                import logging
                logging.getLogger(__name__).error(
                    "Event handler error for %s: %s", event_type, e
                )

    async def emit_async(self, event_type: str, data: dict[str, Any]) -> None:
        """Emit an event asynchronously to all handlers.

        Args:
            event_type: The event type
            data: Event payload
        """
        await self.emit(event_type, data)

    def clear(self) -> None:
        """Clear all handlers."""
        self._handlers.clear()


# Global event bus instance for the application
_event_bus: EventBus | None = None


def get_event_bus() -> EventBus:
    """Get the global event bus instance."""
    global _event_bus
    if _event_bus is None:
        _event_bus = EventBus()
    return _event_bus
