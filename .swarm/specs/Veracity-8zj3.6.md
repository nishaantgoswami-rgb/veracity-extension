# 8zj3.6 — Python repository: FocusRepository

## Target File

Create `engine/src/repositories/focus_repo.py`

## Reference

Read `engine/src/repositories/inquiry_repo.py` **carefully** and mirror its patterns exactly:
- Constructor takes `asyncpg.Pool`
- `async with self._pool.acquire() as conn:` for every DB operation
- Return `dict[str, Any]` from SELECT queries (using `dict(row)`)
- Parse JSONB fields back from bytes if needed
- user_id scoping on every query for multi-tenancy

## What To Do

### Exact Code to Write

```python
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
```

Copy the above Python code **exactly** into `engine/src/repositories/focus_repo.py`.

## What NOT to Do

- Do NOT modify `engine/src/repositories/inquiry_repo.py`
- Do NOT use `connection` instead of `conn` — match existing convention
- Do NOT return Pydantic models — return `dict[str, Any]` (the API layer converts)
- Do NOT use `fetchval` — use `fetchrow` and `fetch` (match existing pattern)
- Do NOT add connection pool lifecycle methods — that's handled by `db.py`
- Do NOT add any caching logic
- Do NOT add type validation in the repo — that's the API layer's job

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/engine
python -c "from src.repositories.focus_repo import FocusRepository; print('Import OK')"
# Verify method signatures exist
python -c "
from src.repositories.focus_repo import FocusRepository
import inspect
methods = [m for m in dir(FocusRepository) if not m.startswith('_')]
print('Methods:', methods)
assert 'create_focus' in methods
assert 'get_focus' in methods
assert 'list_focuses' in methods
assert 'update_focus' in methods
assert 'delete_focus' in methods
assert 'link_inquiry' in methods
assert 'unlink_inquiry' in methods
assert 'get_linked_inquiries' in methods
assert 'get_focus_for_inquiry' in methods
print('All methods present')
"
```
