"""Repository for persisting investigations to Postgres."""
import json

import asyncpg


class InvestigationRepository:
    """Handles database operations for investigations.

    All queries are scoped by user_id for multi-tenancy.
    """

    def __init__(self, pool: asyncpg.Pool) -> None:
        self._pool = pool

    async def create(
        self,
        id: str,
        user_id: str,
        query: str,
        depth: str,
        inquiry_id: str | None = None,
    ) -> None:
        """INSERT a new investigation with status='pending'."""
        if self._pool is None:
            return
        async with self._pool.acquire() as conn:
            await conn.execute(
                """
                INSERT INTO investigations (id, user_id, query, depth, inquiry_id, status)
                VALUES ($1, $2, $3, $4, $5, 'pending')
                """,
                id,
                user_id,
                query,
                depth,
                inquiry_id,
            )

    async def update_status(
        self,
        id: str,
        user_id: str,
        status: str,
        result: dict | None = None,
        error_message: str | None = None,
    ) -> None:
        """UPDATE investigation status, optionally result (JSONB) and error."""
        if self._pool is None:
            return
        result_json = json.dumps(result) if result is not None else None
        async with self._pool.acquire() as conn:
            await conn.execute(
                """
                UPDATE investigations
                SET status = $2, result = $3, error_message = $4, updated_at = NOW()
                WHERE id = $1 AND user_id = $5
                """,
                id,
                status,
                result_json,
                error_message,
                user_id,
            )

    async def get(self, id: str, user_id: str) -> dict | None:
        """SELECT investigation WHERE id=$1 AND user_id=$2."""
        if self._pool is None:
            return None
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                SELECT * FROM investigations WHERE id = $1 AND user_id = $2
                """,
                id,
                user_id,
            )
            return dict(row) if row else None

    async def list_by_user(self, user_id: str, limit: int = 20) -> list[dict]:
        """SELECT investigations WHERE user_id=$1 ORDER BY updated_at DESC."""
        if self._pool is None:
            return []
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM investigations
                WHERE user_id = $1
                ORDER BY updated_at DESC
                LIMIT $2
                """,
                user_id,
                limit,
            )
            return [dict(row) for row in rows]
