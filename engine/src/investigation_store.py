"""In-memory store for active and completed investigations, with optional DB persistence."""
from __future__ import annotations

import asyncio
import logging
from typing import TYPE_CHECKING

from .orchestrator.types import InvestigationResult

if TYPE_CHECKING:
    from .repositories.investigation_repo import InvestigationRepository

logger = logging.getLogger(__name__)


class InvestigationStore:
    """Tracks active investigations and stores results.

    Optionally persists to Postgres via an InvestigationRepository.
    Keeps in-memory Queue for real-time SSE streaming to connected clients.
    """

    def __init__(self, repo: InvestigationRepository | None = None) -> None:
        self._results: dict[str, InvestigationResult] = {}
        self._queues: dict[str, asyncio.Queue] = {}
        self._repo = repo
        # Track user_id per investigation so we can scope DB writes
        self._users: dict[str, str] = {}

    # -------------------------------------------------------------------------
    # Queue management (SSE real-time streaming)
    # -------------------------------------------------------------------------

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

    # -------------------------------------------------------------------------
    # Investigation lifecycle
    # -------------------------------------------------------------------------

    async def create_investigation(
        self,
        investigation_id: str,
        user_id: str,
        query: str,
        depth: str,
        inquiry_id: str | None = None,
    ) -> None:
        """Create an investigation: set up queue and persist to DB if repo is available."""
        self.create_queue(investigation_id)
        self._users[investigation_id] = user_id
        if self._repo:
            try:
                await self._repo.create(
                    id=investigation_id,
                    user_id=user_id,
                    query=query,
                    depth=depth,
                    inquiry_id=inquiry_id,
                )
            except Exception:
                logger.warning(
                    "Failed to persist investigation creation",
                    exc_info=True,
                )

    def store_result(self, investigation_id: str, result: InvestigationResult) -> None:
        """Store a completed investigation result (in-memory) and persist to DB async."""
        self._results[investigation_id] = result
        # Clean up queue — SSE clients receive the sentinel via publish_event(None)
        self._queues.pop(investigation_id, None)
        if self._repo:
            asyncio.create_task(
                self._persist_result(investigation_id, result)
            )

    async def _persist_result(
        self, investigation_id: str, result: InvestigationResult
    ) -> None:
        """Async DB write of investigation result. Falls back gracefully."""
        user_id = self._users.get(investigation_id)
        if user_id is None:
            logger.warning(
                "No user_id found for investigation %s, skipping DB persist",
                investigation_id,
            )
            return
        try:
            await self._repo.update_status(
                id=investigation_id,
                user_id=user_id,
                status="complete",
                result=result.model_dump(),
            )
        except Exception:
            logger.warning(
                "Failed to persist investigation result",
                exc_info=True,
            )

    # -------------------------------------------------------------------------
    # Result retrieval
    # -------------------------------------------------------------------------

    def get_result(self, investigation_id: str) -> InvestigationResult | None:
        """Synchronous in-memory lookup only."""
        return self._results.get(investigation_id)

    async def get_result_async(self, investigation_id: str) -> InvestigationResult | None:
        """Async lookup: in-memory first, then DB fallback if repo is configured."""
        result = self._results.get(investigation_id)
        if result is not None:
            return result
        if self._repo:
            user_id = self._users.get(investigation_id)
            if user_id:
                try:
                    row = await self._repo.get(investigation_id, user_id)
                    if row and row.get("result"):
                        return InvestigationResult(**row["result"])
                except Exception:
                    logger.warning(
                        "Failed to fetch investigation from DB",
                        exc_info=True,
                    )
        return None

    # -------------------------------------------------------------------------
    # Utilities
    # -------------------------------------------------------------------------

    def has_investigation(self, investigation_id: str) -> bool:
        """Check if an investigation exists (active or complete)."""
        return investigation_id in self._queues or investigation_id in self._results
