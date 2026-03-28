# DB-backed InvestigationStore

## Bead: Veracity-tmgh.6

## Description

Modify engine/src/investigation_store.py to accept optional InvestigationRepository. Write to DB on create/store_result. Fall back to DB on get_result if not in memory. Keep in-memory Queue for real-time SSE.

## Files

- `engine/src/investigation_store.py` — MODIFY: add DB persistence

## Details

### Changes

1. Add `repo` parameter to `__init__`:

```python
class InvestigationStore:
    def __init__(self, repo: InvestigationRepository | None = None):
        self._results: dict[str, InvestigationResult] = {}
        self._queues: dict[str, asyncio.Queue] = {}
        self._repo = repo
```

2. On `create_queue()` or wherever investigation starts — persist to DB:

```python
async def create_investigation(self, investigation_id: str, user_id: str,
                                query: str, depth: str, inquiry_id: str | None = None):
    self.create_queue(investigation_id)
    if self._repo:
        try:
            await self._repo.create(investigation_id, user_id, query, depth, inquiry_id)
        except Exception:
            logger.warning("Failed to persist investigation creation", exc_info=True)
```

3. On `store_result()` — also persist:

```python
def store_result(self, investigation_id: str, result: InvestigationResult):
    self._results[investigation_id] = result
    if investigation_id in self._queues:
        del self._queues[investigation_id]
    if self._repo:
        asyncio.create_task(self._persist_result(investigation_id, result))

async def _persist_result(self, investigation_id: str, result: InvestigationResult):
    try:
        await self._repo.update_status(investigation_id, "complete", result=result.model_dump())
    except Exception:
        logger.warning("Failed to persist investigation result", exc_info=True)
```

4. On `get_result()` — fall back to DB:

```python
async def get_result_async(self, investigation_id: str) -> InvestigationResult | None:
    result = self._results.get(investigation_id)
    if result is not None:
        return result
    if self._repo:
        try:
            row = await self._repo.get(investigation_id, "__any__")
            if row and row.get("result"):
                return InvestigationResult(**row["result"])
        except Exception:
            logger.warning("Failed to fetch investigation from DB", exc_info=True)
    return None
```

Note: The existing `get_result()` is synchronous. Add an async version `get_result_async()` and update callers in `engine/src/api/__init__.py` to use it.

**CRITICAL**: Keep the in-memory Queue mechanism unchanged — it's needed for real-time SSE streaming to connected clients.

## Reference

See `engine/src/investigation_store.py` for current implementation.
See `engine/src/repositories/investigation_repo.py` for InvestigationRepository.
