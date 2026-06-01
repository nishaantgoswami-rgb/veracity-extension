"""Focus repository — asyncpg persistence for focuses and inquiry linking."""
import json
import time
import uuid
from typing import Any

import asyncpg


class FocusRepository:
    """Postgres-backed focus storage with multi-tenancy via user_id scoping."""

    def __init__(self, pool: asyncpg.Pool) -> None:
        self._pool = pool

    @staticmethod
    def _generate_id() -> str:
        """Generate a focus ID matching the project convention."""
        return f"foc_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    async def create_focus(
        self,
        user_id: str,
        type: str,
        title: str,
        focus_statement: str | None = None,
    ) -> dict[str, Any]:
        """INSERT new focus. Returns the created focus as a dict."""
        focus_id = self._generate_id()
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                INSERT INTO focuses (id, user_id, type, title, focus_statement)
                VALUES ($1, $2, $3, $4, $5)
                RETURNING *
                """,
                focus_id,
                user_id,
                type,
                title,
                focus_statement,
            )
            return dict(row)

    async def ensure_focus(
        self,
        focus_id: str,
        user_id: str,
        type: str = "investigation",
        title: str = "Investigation Workspace",
    ) -> None:
        """Idempotently ensure a focuses row exists for the given id.

        Investigation workspaces live in the Rust-owned `workspaces` table (UUID id)
        but the KG tables (kg_nodes/kg_edges) FK to `focuses(id)`. The investigation's
        focus_id is its workspace_id, so a backing focuses row keyed by workspace_id
        must exist before the engine can persist any KG node/edge. Without this, every
        upsert_node/upsert_edge violates the foreign key (Veracity-q4pj / C1).

        Uses ON CONFLICT DO NOTHING so it is safe to call on every engine start and
        never clobbers an existing focus (title/user_id stay as originally set).
        """
        async with self._pool.acquire() as conn:
            await conn.execute(
                """
                INSERT INTO focuses (id, user_id, type, title)
                VALUES ($1, $2, $3, $4)
                ON CONFLICT (id) DO NOTHING
                """,
                focus_id,
                user_id,
                type,
                title,
            )

    async def get_focus(self, id: str, user_id: str) -> dict[str, Any] | None:
        """SELECT focus WHERE id=$1 AND user_id=$2. Returns dict or None."""
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                "SELECT * FROM focuses WHERE id = $1 AND user_id = $2",
                id,
                user_id,
            )
            if row is None:
                return None
            return dict(row)

    async def list_focuses(
        self,
        user_id: str,
        type: str | None = None,
        limit: int = 30,
        offset: int = 0,
    ) -> list[dict[str, Any]]:
        """SELECT focuses for user, optionally filtered by type, ordered by updated_at DESC."""
        async with self._pool.acquire() as conn:
            if type is not None:
                rows = await conn.fetch(
                    """
                    SELECT * FROM focuses
                    WHERE user_id = $1 AND type = $2
                    ORDER BY updated_at DESC
                    LIMIT $3 OFFSET $4
                    """,
                    user_id,
                    type,
                    limit,
                    offset,
                )
            else:
                rows = await conn.fetch(
                    """
                    SELECT * FROM focuses
                    WHERE user_id = $1
                    ORDER BY updated_at DESC
                    LIMIT $2 OFFSET $3
                    """,
                    user_id,
                    limit,
                    offset,
                )
            return [dict(row) for row in rows]

    async def update_focus(
        self,
        id: str,
        user_id: str,
        title: str | None = None,
        focus_statement: str | None = None,
        status: str | None = None,
        engine_status: str | None = None,
    ) -> dict[str, Any] | None:
        """UPDATE focus fields. Only updates non-None fields. Returns updated focus or None."""
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                UPDATE focuses
                SET title = COALESCE($3, title),
                    focus_statement = COALESCE($4, focus_statement),
                    status = COALESCE($5, status),
                    engine_status = COALESCE($6, engine_status),
                    updated_at = NOW()
                WHERE id = $1 AND user_id = $2
                RETURNING *
                """,
                id,
                user_id,
                title,
                focus_statement,
                status,
                engine_status,
            )
            if row is None:
                return None
            return dict(row)

    async def delete_focus(self, id: str, user_id: str) -> bool:
        """DELETE focus WHERE id=$1 AND user_id=$2. CASCADE deletes linked data.
        Returns True if a row was deleted."""
        async with self._pool.acquire() as conn:
            result = await conn.execute(
                "DELETE FROM focuses WHERE id = $1 AND user_id = $2",
                id,
                user_id,
            )
            return result != "DELETE 0"

    # ── Inquiry linking ──

    async def link_inquiry(
        self, focus_id: str, inquiry_id: str, linked_by: str = "user"
    ) -> None:
        """INSERT into inquiry_focus_links. Also sets inquiries.focus_id for quick lookup.
        Idempotent — uses ON CONFLICT DO NOTHING."""
        async with self._pool.acquire() as conn:
            async with conn.transaction():
                await conn.execute(
                    """
                    INSERT INTO inquiry_focus_links (focus_id, inquiry_id, linked_by)
                    VALUES ($1, $2, $3)
                    ON CONFLICT (focus_id, inquiry_id) DO NOTHING
                    """,
                    focus_id,
                    inquiry_id,
                    linked_by,
                )
                await conn.execute(
                    "UPDATE inquiries SET focus_id = $1 WHERE id = $2",
                    focus_id,
                    inquiry_id,
                )

    async def unlink_inquiry(self, focus_id: str, inquiry_id: str) -> None:
        """DELETE from inquiry_focus_links and clear inquiries.focus_id."""
        async with self._pool.acquire() as conn:
            async with conn.transaction():
                await conn.execute(
                    "DELETE FROM inquiry_focus_links WHERE focus_id = $1 AND inquiry_id = $2",
                    focus_id,
                    inquiry_id,
                )
                await conn.execute(
                    "UPDATE inquiries SET focus_id = NULL WHERE id = $1 AND focus_id = $2",
                    inquiry_id,
                    focus_id,
                )

    async def get_linked_inquiries(
        self, focus_id: str, user_id: str
    ) -> list[dict[str, Any]]:
        """SELECT inquiries linked to a focus, with ownership check."""
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT i.*, l.linked_at, l.linked_by
                FROM inquiries i
                JOIN inquiry_focus_links l ON l.inquiry_id = i.id
                WHERE l.focus_id = $1 AND i.user_id = $2
                ORDER BY l.linked_at DESC
                """,
                focus_id,
                user_id,
            )
            results = []
            for row in rows:
                result = dict(row)
                if isinstance(result.get("sources"), bytes):
                    result["sources"] = json.loads(result["sources"])
                results.append(result)
            return results

    async def get_focus_for_inquiry(
        self, inquiry_id: str, user_id: str
    ) -> dict[str, Any] | None:
        """Get the focus linked to an inquiry (if any)."""
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                SELECT f.* FROM focuses f
                JOIN inquiry_focus_links l ON l.focus_id = f.id
                WHERE l.inquiry_id = $1 AND f.user_id = $2
                LIMIT 1
                """,
                inquiry_id,
                user_id,
            )
            if row is None:
                return None
            return dict(row)
