# Investigation repository

## Bead: Veracity-tmgh.3

## Description

Create engine/src/repositories/investigation_repo.py with InvestigationRepository class. Methods: create, update_status, get, list_by_user. Wraps asyncpg, scoped by user_id.

## Files

- `engine/src/repositories/investigation_repo.py` — NEW: InvestigationRepository class
- `engine/src/repositories/__init__.py` — UPDATE: also export InvestigationRepository

## Details

### InvestigationRepository

```python
import json
import asyncpg

class InvestigationRepository:
    def __init__(self, pool: asyncpg.Pool):
        self._pool = pool

    async def create(self, id: str, user_id: str, query: str, depth: str,
                    inquiry_id: str | None = None) -> None:
        """INSERT new investigation with status='pending'."""

    async def update_status(self, id: str, status: str, result: dict | None = None,
                           error_message: str | None = None) -> None:
        """UPDATE investigation status, optionally result (JSONB) and error. Update updated_at."""

    async def get(self, id: str, user_id: str) -> dict | None:
        """SELECT investigation WHERE id=$1 AND user_id=$2."""

    async def list_by_user(self, user_id: str, limit: int = 20) -> list[dict]:
        """SELECT investigations WHERE user_id=$1 ORDER BY updated_at DESC."""
```

**Key patterns:**
- Same asyncpg patterns as InquiryRepository
- `result` field stores full InvestigationResult as JSONB via `json.dumps()`
- All queries scoped by user_id

## Reference

See `engine/src/db.py` for the connection pool.
See `engine/src/repositories/inquiry_repo.py` for the same repository pattern.
