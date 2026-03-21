# Review: Veracity-tmgh.2

## Verdict: FAIL

## Summary

The implementation correctly follows asyncpg patterns (parameterized queries, context manager for pool.acquire, JSONB serialization) and passes linting, but contains **two critical security vulnerabilities**: `update_status` and `save_message` are missing `user_id` scoping, allowing cross-tenant data access.

## Issues (must fix)

- [ ] **[CRITICAL - Security]** `update_status` method is missing `user_id` in WHERE clause. Currently: `WHERE id = $1`. Should be: `WHERE id = $1 AND user_id = $2`. Without this, any authenticated user can modify the status of any inquiry.

- [ ] **[CRITICAL - Security]** `save_message` method is missing `user_id` scoping entirely. Currently inserts into `inquiry_messages` with only `inquiry_id`. Should verify user ownership via JOIN to `inquiries` table (similar to how `get_messages` does it).

- [ ] **[Medium]** No handling for `asyncpg.UniqueViolationError` in `create_inquiry` and `save_message`. These can fail with unique constraint violations under concurrent access. Should catch and either re-raise as a domain-specific exception or return a result indicating the failure.

## Suggestions (non-blocking)

- Consider wrapping related operations (e.g., `update_status` + `save_message`) in a transaction for atomicity
- Add `Optional[InquiryRepository]` pattern for graceful degradation when `postgres_url` is empty (though this may be handled at a higher layer)
- Consider adding a `get_pool()` function that returns `None` if uninitialized, allowing `None`-guard pattern

## What Works

- All methods use parameterized queries (`$1`, `$2`, etc.) — no string interpolation
- Uses `pool.acquire()` context manager correctly (no connection leaks)
- JSONB fields properly serialized with `json.dumps()` and deserialized when read from bytes
- Multi-tenancy correctly implemented in: `create_inquiry`, `get_inquiry`, `list_inquiries`, `get_messages`, `delete_inquiry`, `set_workspace`
- Type hints on all public functions
- ruff linting passes (`uv run ruff check src/repositories/` → All checks passed)
- Code style matches project conventions
