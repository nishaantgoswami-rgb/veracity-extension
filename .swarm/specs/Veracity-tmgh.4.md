# Persist inquiry orchestrator

## Bead: Veracity-tmgh.4

## Description

Modify engine/src/orchestrator/inquiry.py run_inquiry() to accept optional InquiryRepository param. Add DB writes at each step: create on start, update on search, update on complete/error. Keep SSE generator signature. Graceful degradation if repo is None.

## Files

- `engine/src/orchestrator/inquiry.py` — MODIFY: add persistence calls

## Details

### Changes to run_inquiry()

Add `repo` parameter (optional, defaults to None):

```python
async def run_inquiry(
    query: str,
    language: str = "en",
    user_id: str = "anonymous",
    inquiry_id: str | None = None,
    repo: InquiryRepository | None = None,
) -> AsyncGenerator[str, None]:
```

If `inquiry_id` is None, generate one as before.

Add DB writes at each step (all guarded by `if repo:`):

1. **On start**: `await repo.create_inquiry(inquiry_id, user_id, query, language)`
2. **After search**: `await repo.update_status(inquiry_id, "searching")` then after results: `await repo.update_status(inquiry_id, "streaming")`
3. **On complete**: `await repo.update_status(inquiry_id, "complete", response_text=full_response, sources=results_list)`
4. **On error**: `await repo.update_status(inquiry_id, "error", error_message=str(e))`

Also save key messages via `repo.save_message()`:
- The query message (kind="query")
- The response message (kind="chat", with full_response text)

**CRITICAL**: Wrap all repo calls in try/except to prevent DB errors from breaking the SSE stream. Log warnings on failure but continue.

```python
if repo:
    try:
        await repo.create_inquiry(inquiry_id, user_id, query, language)
    except Exception:
        logger.warning("Failed to persist inquiry start", exc_info=True)
```

**Do NOT change the SSE event format** — the frontend depends on it.

## Reference

See `engine/src/orchestrator/inquiry.py` for current implementation.
See `engine/src/repositories/inquiry_repo.py` for InquiryRepository.
