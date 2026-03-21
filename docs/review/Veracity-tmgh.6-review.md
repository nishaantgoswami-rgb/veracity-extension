# Review: Veracity-tmgh.6

### Status: PASS

## Summary

Implemented DB-backed `InvestigationStore` with optional `InvestigationRepository` persistence. All spec items implemented correctly: optional repo parameter, `create_investigation()` with DB write, `store_result()` with async persistence via `asyncio.create_task()`, and `get_result_async()` with in-memory-first then DB fallback. The implementation gracefully degrades when `postgres_url` is not configured.

## Implementation Verification

### Spec Compliance
- ✅ `__init__(repo: InvestigationRepository | None = None)` - matches spec exactly
- ✅ `create_investigation()` - persists to DB on create, gracefully handles exceptions
- ✅ `store_result()` - stores in-memory, schedules async DB persist via `_persist_result()`
- ✅ `get_result_async()` - in-memory lookup first, DB fallback with user_id scoping
- ✅ Queue mechanism unchanged for real-time SSE streaming
- ✅ New async API `get_result_async()` added, callers updated in `api/__init__.py`

### Multi-tenancy
- ✅ All DB queries properly scoped by `user_id`
- ✅ `_users` dict tracks user_id per investigation for proper scoping
- ✅ `repo.get()` and `repo.update_status()` both require user_id

### Graceful Degradation
- ✅ Works when `postgres_url` is empty (no DB) - creates `InvestigationStore()` without repo
- ✅ Repository is `None`-guarded throughout
- ✅ DB failures logged as warnings, not exceptions

### Code Quality
- ✅ All ruff checks pass
- ✅ Type hints on all public functions
- ✅ Uses `asyncio.create_task()` for non-blocking persistence
- ✅ Proper use of `pool.acquire()` context manager in repo
- ✅ Uses parameterized queries ($1, $2, etc.) in InvestigationRepository
- ✅ Uses `json.dumps()` for JSONB serialization

### API Design
- ✅ `get_investigation()` uses `await store.get_result_async()` for DB fallback
- ✅ RESTful conventions maintained

## Minor Observations (non-blocking)

1. **Memory for `_users`**: The `_users` dict stores user_id per investigation. Failed investigations (where `store_result()` is never called) will leave entries in `_users`. This is acceptable as it's a simple dict and failed investigations are the exception.

2. **No `UniqueViolationError` handling**: While `_persist_result()` calls `update_status()` (UPDATE, not INSERT), if asyncpg raises a connection error mid-write, the result won't be persisted. This is acceptable per the graceful degradation philosophy.

## Verification Commands Run

```bash
ruff check src/investigation_store.py src/main.py src/api/__init__.py src/repositories/investigation_repo.py
# All checks passed!
```

## Files Changed

- `engine/src/investigation_store.py` - Core implementation (117 lines added)
- `engine/src/api/__init__.py` - Updated to use `create_investigation()` and `get_result_async()` (32 lines changed)
- `engine/src/main.py` - Initialize `InvestigationRepository` and pass to `InvestigationStore` (19 lines changed)
