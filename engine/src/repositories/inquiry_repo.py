"""Inquiry repository — asyncpg persistence for inquiries and messages."""
import json
from typing import Any

import asyncpg
from asyncpg import UniqueViolationError


class InquiryRepository:
    """Postgres-backed inquiry storage with multi-tenancy via user_id scoping."""

    def __init__(self, pool: asyncpg.Pool) -> None:
        self._pool = pool

    async def create_inquiry(
        self, id: str, user_id: str, query: str, language: str = "en"
    ) -> None:
        """INSERT new inquiry with status='pending', title from first 60 chars of query.
        Raises UniqueViolationError if inquiry id already exists."""
        title = query[:60] if len(query) >= 60 else query
        async with self._pool.acquire() as conn:
            try:
                await conn.execute(
                    """
                    INSERT INTO inquiries (id, user_id, title, status, query, language)
                    VALUES ($1, $2, $3, 'pending', $4, $5)
                    """,
                    id,
                    user_id,
                    title,
                    query,
                    language,
                )
            except UniqueViolationError:
                raise

    async def update_status(
        self,
        id: str,
        user_id: str,
        status: str,
        response_text: str | None = None,
        sources: list[Any] | None = None,
        error_message: str | None = None,
    ) -> None:
        """UPDATE inquiry status and optionally response_text, sources (as JSONB), error_message.
        Also update updated_at to NOW(). Requires user_id for multi-tenancy."""
        async with self._pool.acquire() as conn:
            await conn.execute(
                """
                UPDATE inquiries
                SET status = $3,
                    response_text = COALESCE($4, response_text),
                    sources = COALESCE($5, sources),
                    error_message = COALESCE($6, error_message),
                    updated_at = NOW()
                WHERE id = $1 AND user_id = $2
                """,
                id,
                user_id,
                status,
                response_text,
                json.dumps(sources) if sources is not None else None,
                error_message,
            )

    async def save_message(
        self, inquiry_id: str, user_id: str, message_id: str, kind: str, payload: dict[str, Any]
    ) -> None:
        """INSERT into inquiry_messages. payload is stored as JSONB via json.dumps().
        Requires user_id for multi-tenancy — verifies inquiry ownership via JOIN.
        Raises UniqueViolationError if message id already exists."""
        async with self._pool.acquire() as conn:
            try:
                await conn.execute(
                    """
                    INSERT INTO inquiry_messages (id, inquiry_id, kind, payload)
                    SELECT $1, $2, $3, $4
                    FROM inquiries WHERE id = $2 AND user_id = $5
                    """,
                    message_id,
                    inquiry_id,
                    kind,
                    json.dumps(payload),
                    user_id,
                )
            except UniqueViolationError:
                raise

    async def get_inquiry(self, id: str, user_id: str) -> dict[str, Any] | None:
        """SELECT inquiry WHERE id=$1 AND user_id=$2. Return dict or None."""
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                "SELECT * FROM inquiries WHERE id = $1 AND user_id = $2",
                id,
                user_id,
            )
            if row is None:
                return None
            result = dict(row)
            # Parse JSONB fields back from bytes if needed
            if isinstance(result.get("sources"), bytes):
                result["sources"] = json.loads(result["sources"])
            return result

    async def list_inquiries(
        self, user_id: str, limit: int = 30, offset: int = 0
    ) -> list[dict[str, Any]]:
        """SELECT inquiries WHERE user_id=$1 ORDER BY updated_at DESC LIMIT/OFFSET."""
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM inquiries
                WHERE user_id = $1
                ORDER BY updated_at DESC
                LIMIT $2 OFFSET $3
                """,
                user_id,
                limit,
                offset,
            )
            results = []
            for row in rows:
                result = dict(row)
                # Parse JSONB fields back from bytes if needed
                if isinstance(result.get("sources"), bytes):
                    result["sources"] = json.loads(result["sources"])
                results.append(result)
            return results

    async def get_messages(
        self, inquiry_id: str, user_id: str
    ) -> list[dict[str, Any]]:
        """SELECT messages for inquiry, with ownership check via JOIN to inquiries table."""
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT m.* FROM inquiry_messages m
                JOIN inquiries i ON i.id = m.inquiry_id
                WHERE m.inquiry_id = $1 AND i.user_id = $2
                ORDER BY m.created_at ASC
                """,
                inquiry_id,
                user_id,
            )
            results = []
            for row in rows:
                result = dict(row)
                # Parse JSONB payload back from bytes if needed
                if isinstance(result.get("payload"), bytes):
                    result["payload"] = json.loads(result["payload"])
                results.append(result)
            return results

    async def delete_inquiry(self, id: str, user_id: str) -> bool:
        """DELETE inquiry WHERE id=$1 AND user_id=$2. CASCADE deletes messages.

        Returns True if a row was deleted, False otherwise.
        """
        async with self._pool.acquire() as conn:
            result = await conn.execute(
                "DELETE FROM inquiries WHERE id = $1 AND user_id = $2",
                id,
                user_id,
            )
            # execute returns 'DELETE N' where N is number of rows deleted
            return result != "DELETE 0"

    async def set_workspace(
        self, id: str, user_id: str, workspace_id: str | None
    ) -> None:
        """UPDATE inquiry SET workspace_id WHERE id AND user_id match."""
        async with self._pool.acquire() as conn:
            await conn.execute(
                "UPDATE inquiries SET workspace_id = $3 WHERE id = $1 AND user_id = $2",
                id,
                user_id,
                workspace_id,
            )
