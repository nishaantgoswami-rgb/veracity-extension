# Review: Veracity-jabi.1 — Persist ResearcherEngine KG to Postgres

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: engine/src/orchestrator/researcher_engine.py:173
Problem: `_persist_kg_to_db` generates new UUIDs for edges on every call (`id=str(uuid.uuid4())`), causing duplicate edge rows in `kg_edges` on each cycle. The edge from the in-memory graph has a stable ID, but the persist method ignores it and generates a new one each time.
Fix: Use the existing `conn.get("id")` from the in-memory graph instead of generating a new UUID:
```python
# Current (wrong):
await self._kg_repo.upsert_edge(
    id=str(uuid.uuid4()),  # Always new — causes duplicates!
    ...
)
# Should be:
await self._kg_repo.upsert_edge(
    id=conn.get("id", str(uuid.uuid4())),  # Preserve existing ID
    ...
)
```

### Issue 2 (highest priority)
File: engine/src/repositories/kg_repo.py:334,371,396,404,414
Problem: The spec mandates `if self._pool is None: return` guards in `upsert_node`, `upsert_edge`, `load_nodes`, `load_edges`, and `log_activity`, but none of these methods have that check. When `KgRepository` is constructed with a `None` pool (as the API intends for graceful degradation), all five methods will raise `AttributeError: 'NoneType' object has no attribute 'acquire'`.
Fix: Add the pool guard at the top of each method:
```python
async def upsert_node(...) -> None:
    if self._pool is None:
        return
    # ... rest of method
```

### Issue 3 (highest priority)
File: engine/src/api/investigation_engine.py:24-25
Problem: The defensive `kg_repo = KgRepository(pool) if pool else None` check is dead code. `get_pool()` in `engine/src/db.py:29` raises `RuntimeError` if the pool is uninitialized — it never returns `None`. So `kg_repo` will always be a `KgRepository` instance, even when the DB is uninitialized, which will cause `AttributeError` at call time rather than graceful degradation.
Fix: Wrap in try/except or check pool initialization differently:
```python
try:
    pool = get_pool()
    kg_repo = KgRepository(pool)
except RuntimeError:
    kg_repo = None
```

### Issue 4 (medium priority)
File: engine/src/orchestrator/researcher_engine.py:134
Problem: `_persist_kg_to_db` makes N+1 separate `acquire()`/`execute()` calls (one per claim, source, and connection plus one for activity log) with no transaction wrapper. If any call fails mid-batch, the DB ends up in a partial-write state (some claims saved, others not).
Fix: Wrap the batch in a transaction:
```python
async with self._kg_repo._pool.acquire() as conn:
    async with conn.transaction():
        for claim in ...:
            await conn.execute(...)
        # etc.
```

### Issue 5 (low priority)
File: engine/src/repositories/kg_repo.py:396,404
Problem: Return type annotation is `list[dict[str, Any]]` instead of spec's `list[dict]`. Minor typing difference — functionally equivalent.
Fix: No action needed; `list[dict[str, Any]]` is more precise and compatible.

### Summary

The implementation is structurally correct — all five target files exist, the constructor accepts `kg_repo` and `focus_id`, `start()` loads from DB when repo is available, `_apply_updates` calls `_persist_kg_to_db`, and `stop()` fires a final flush. The migration file has the correct 1 CREATE TABLE + 3 CREATE INDEX statements.

However, three critical issues block correctness:

1. **Edge duplication** — new UUIDs generated on every persist cycle will inflate `kg_edges` indefinitely.
2. **Missing pool guards** — five core `KgRepository` methods lack `if self._pool is None` guards, so the graceful-degradation design (documented in the spec and consistent with `investigation_repo.py`) is broken.
3. **Dead pool check in API** — `kg_repo` is always constructed because `get_pool()` raises instead of returning None, defeating the intended fallback.

Issue 4 (missing transaction) is a correctness concern for production reliability.
