# Inquiry repository

## Bead: Veracity-tmgh.2

## Description

Create engine/src/repositories/inquiry_repo.py with InquiryRepository class wrapping asyncpg. Methods: create_inquiry, update_status, save_message, get_inquiry, list_inquiries, get_messages, delete_inquiry, set_workspace. All queries scoped by user_id. Create engine/src/repositories/__init__.py.

## Files

- `engine/src/repositories/__init__.py` — NEW: package init, export InquiryRepository
- `engine/src/repositories/inquiry_repo.py` — NEW: InquiryRepository class

## Details

### InquiryRepository

All methods take `user_id` and include it in WHERE clauses for multi-tenancy.

```python
import json
import asyncpg

class InquiryRepository:
    def __init__(self, pool: asyncpg.Pool):
        self._pool = pool

    async def create_inquiry(self, id: str, user_id: str, query: str, language: str = "en") -> None:
        """INSERT new inquiry with status='pending', title from first 60 chars of query."""

    async def update_status(self, id: str, status: str, response_text: str | None = None,
                           sources: list | None = None, error_message: str | None = None) -> None:
        """UPDATE inquiry status and optionally response_text, sources (as JSONB), error_message.
        Also update updated_at to NOW()."""

    async def save_message(self, inquiry_id: str, message_id: str, kind: str, payload: dict) -> None:
        """INSERT into inquiry_messages. payload is stored as JSONB via json.dumps()."""

    async def get_inquiry(self, id: str, user_id: str) -> dict | None:
        """SELECT inquiry WHERE id=$1 AND user_id=$2. Return dict or None."""

    async def list_inquiries(self, user_id: str, limit: int = 30, offset: int = 0) -> list[dict]:
        """SELECT inquiries WHERE user_id=$1 ORDER BY updated_at DESC LIMIT/OFFSET."""

    async def get_messages(self, inquiry_id: str, user_id: str) -> list[dict]:
        """SELECT messages for inquiry, with ownership check via JOIN to inquiries table."""

    async def delete_inquiry(self, id: str, user_id: str) -> bool:
        """DELETE inquiry WHERE id=$1 AND user_id=$2. CASCADE deletes messages. Return True if deleted."""

    async def set_workspace(self, id: str, user_id: str, workspace_id: str | None) -> None:
        """UPDATE inquiry SET workspace_id WHERE id AND user_id match."""
```

**Key patterns:**
- Use parameterized queries: `$1`, `$2`, etc. NEVER string interpolation.
- Use `json.dumps()` for JSONB fields.
- Use `pool.acquire()` context manager.
- Return `dict(row)` from fetchrow, `[dict(r) for r in rows]` from fetch.
- Parse JSONB fields back with `json.loads()` if needed.

## Reference

See `engine/src/db.py` for the connection pool (get_pool()).
