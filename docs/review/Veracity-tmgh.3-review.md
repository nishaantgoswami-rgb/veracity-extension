# Review: Veracity-tmgh.3

## Verdict: NEEDS_CHANGES

## Summary

The implementation correctly follows the spec for method signatures and asyncpg patterns, but has a **critical multi-tenancy security issue** — the `update_status` method is not scoped by `user_id`, allowing any user who knows an investigation's ID to modify its status.

---

## Issues

### 1. [CRITICAL] Missing user_id scoping in `update_status` (Security/Multi-tenancy)

**File:** `engine/src/repositories/investigation_repo.py:41-55`

**Problem:** The `update_status` method does not accept or validate `user_id`, meaning any authenticated user could update the status of any investigation by ID.

```python
async def update_status(
    self,
    id: str,
    status: str,
    result: dict | None = None,
    error_message: str | None = None,
) -> None:
    # No user_id parameter - security vulnerability!
    await conn.execute(
        """
        UPDATE investigations
        SET status = $2, ...
        WHERE id = $1  -- No user_id check here
        """,
        ...
    )
```

**Fix:** Add `user_id: str` parameter and scope the query:

```python
async def update_status(
    self,
    id: str,
    user_id: str,  # Add this
    status: str,
    result: dict | None = None,
    error_message: str | None = None,
) -> None:
    await conn.execute(
        """
        UPDATE investigations
        SET status = $2, result = $3, error_message = $4, updated_at = NOW()
        WHERE id = $1 AND user_id = $5  # Add user_id check
        """,
        id, status, result_json, error_message, user_id,
    )
```

---

## Suggestions (non-blocking)

### 2. Consider graceful degradation for missing DB pool

**File:** `engine/src/repositories/investigation_repo.py`

While not in the spec, consider handling the case where `pool` is `None` or the DB is unavailable:

```python
async def create(self, ...) -> None:
    if self._pool is None:
        return  # or raise a custom exception
    async with self._pool.acquire() as conn:
        ...
```

This would allow the app to function (with degraded features) if `postgres_url` is empty.

### 3. Handle UniqueViolationError for better error messages

The `create` method could catch `asyncpg.UniqueViolationError` to provide clearer feedback when inserting a duplicate ID:

```python
from asyncpg import UniqueViolationError

try:
    await conn.execute(...)
except UniqueViolationError:
    raise ValueError(f"Investigation {id} already exists")
```

### 4. Minor: Missing docstring for `__init__`

Add a docstring to `__init__` for consistency:

```python
def __init__(self, pool: asyncpg.Pool) -> None:
    """Initialize repository with a Postgres connection pool."""
    self._pool = pool
```

---

## What Was Done Well

- ✅ Correct asyncpg patterns (parameterized queries with `$1`, `$2`, etc.)
- ✅ Proper use of `pool.acquire()` context manager (no connection leaks)
- ✅ `json.dumps()` for JSONB serialization
- ✅ Type hints on all public methods
- ✅ `get` properly scoped by both `id` AND `user_id`
- ✅ `list_by_user` properly scoped by `user_id`
- ✅ `create` properly scoped by `user_id`
- ✅ Correct method signatures per spec
- ✅ `__init__.py` exports `InvestigationRepository`

---

## Required Changes Before Merge

1. Add `user_id: str` parameter to `update_status` and scope the UPDATE query by both `id` AND `user_id`
