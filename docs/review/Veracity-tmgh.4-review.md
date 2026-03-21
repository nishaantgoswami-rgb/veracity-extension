# Review: Veracity-tmgh.4

### Status: NEEDS_CHANGES

## Summary

The `run_inquiry()` function in `engine/src/orchestrator/inquiry.py` is correctly implemented with all persistence calls, proper try/except guards, and multi-tenancy scoping. However, the API endpoint in `engine/src/api/inquiry.py` does NOT wire up the `InquiryRepository` — it calls `run_inquiry()` without passing a `repo` argument, so the persistence feature is effectively dead code.

---

## Issues

### 1. [CRITICAL] API endpoint doesn't pass `repo` to `run_inquiry()`

**File:** `engine/src/api/inquiry.py:22-26`

**Problem:** The `/inquiry` endpoint calls `run_inquiry()` without passing the `repo` parameter, causing all DB persistence to be skipped.

```python
# Current (BROKEN):
return StreamingResponse(
    run_inquiry(
        query=body.query,
        language=body.language,
        user_id=x_user_id,
        # repo is NOT passed — defaults to None!
    ),
    ...
)

# Need to wire up the repo:
from ..db import get_pool
from ..repositories import InquiryRepository

pool = get_pool()  # or handle gracefully if pool is None
repo = InquiryRepository(pool)
return StreamingResponse(
    run_inquiry(
        query=body.query,
        language=body.language,
        user_id=x_user_id,
        repo=repo,
    ),
    ...
)
```

**Fix:** Import `get_pool` from `..db`, create an `InquiryRepository` instance, and pass it to `run_inquiry()`. Handle the case where the pool is not initialized (graceful degradation).

---

## What Was Done Well

- ✅ `run_inquiry()` correctly accepts optional `repo` parameter
- ✅ All DB writes properly guarded with `if repo:` and try/except
- ✅ Correct status transitions: `pending` → `searching` → `streaming` → `complete`/`error`
- ✅ Message persistence for both query and chat kinds
- ✅ Multi-tenancy: all queries scoped by `user_id`
- ✅ `update_status` properly uses parameterized queries ($1, $2, etc.)
- ✅ `save_message` verifies ownership via JOIN to inquiries table
- ✅ `json.dumps()` used for JSONB serialization
- ✅ `async with self._pool.acquire()` pattern (no connection leaks)
- ✅ `UniqueViolationError` handling in repository methods
- ✅ SSE event format preserved (no changes)
- ✅ Type hints on all public functions

---

## Suggestions (non-blocking)

### 2. Consider a module-level pool accessor with graceful degradation

The API should handle the case where `postgres_url` is not configured:

```python
from ..db import get_pool
from ..repositories import InquiryRepository

try:
    pool = get_pool()
    repo = InquiryRepository(pool)
except RuntimeError:
    repo = None  # Graceful degradation

return StreamingResponse(
    run_inquiry(..., repo=repo),
    ...
)
```

---

## Required Changes Before Merge

1. Wire up `InquiryRepository` in `engine/src/api/inquiry.py` and pass it to `run_inquiry()`
2. Handle graceful degradation when DB pool is not initialized (repo = None)
