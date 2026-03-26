# jabi.1 — Persist ResearcherEngine KG to Postgres

## Summary

The ResearcherEngine currently maintains its knowledge graph in memory (`self._knowledge_graph`). This task adds write-back to Postgres after each cycle and load-on-start, so the KG survives restarts and is visible to the UI.

## Target Files

- Modify `engine/src/orchestrator/researcher_engine.py`
- Modify `engine/src/api/investigation_engine.py`
- Modify `engine/src/orchestrator/engine_registry.py`
- Create `engine/src/repositories/kg_repo.py`
- Create `engine/src/migrations/006_engine_activity_log.sql`

## Reference

- Read `engine/src/repositories/investigation_repo.py` for repository pattern (asyncpg pool, multi-tenancy via user_id)
- Read `engine/src/migrations/005_kg_tables.sql` (from 8zj3.2) for the `kg_nodes` and `kg_edges` schema — this is where we write
- Read `engine/src/orchestrator/researcher_engine.py` for the current in-memory KG structure

## What To Do

### Step 1: Create KgRepository

Create `engine/src/repositories/kg_repo.py`:

```python
"""Repository for knowledge graph persistence — nodes, edges, activity log."""
import json
import uuid
from datetime import datetime

import asyncpg


class KgRepository:
    """Postgres-backed KG storage scoped by focus_id."""

    def __init__(self, pool: asyncpg.Pool) -> None:
        self._pool = pool

    # ── Nodes ──

    async def upsert_node(
        self,
        id: str,
        focus_id: str,
        label: str,
        node_type: str,
        confidence_score: float = 0.5,
        provenance_type: str = "engine",
        provenance_id: str | None = None,
        metadata: dict | None = None,
        display_name: str | None = None,
    ) -> None:
        """INSERT or UPDATE a KG node."""
        if self._pool is None:
            return
        meta_json = json.dumps(metadata or {})
        confidence_level = (
            "very_high" if confidence_score >= 0.85 else
            "high" if confidence_score >= 0.7 else
            "medium" if confidence_score >= 0.4 else
            "low"
        )
        async with self._pool.acquire() as conn:
            await conn.execute(
                """
                INSERT INTO kg_nodes (id, focus_id, label, node_type, display_name,
                    confidence_score, confidence_level, provenance_type, provenance_id, metadata)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::jsonb)
                ON CONFLICT (id) DO UPDATE SET
                    label = EXCLUDED.label,
                    confidence_score = EXCLUDED.confidence_score,
                    confidence_level = EXCLUDED.confidence_level,
                    metadata = EXCLUDED.metadata,
                    updated_at = NOW()
                """,
                id, focus_id, label, node_type, display_name,
                confidence_score, confidence_level, provenance_type, provenance_id, meta_json,
            )

    async def upsert_edge(
        self,
        id: str,
        focus_id: str,
        from_node_id: str,
        to_node_id: str,
        relationship_type: str,
        label: str | None = None,
        confidence_score: float = 0.5,
        provenance_type: str = "engine",
        provenance_id: str | None = None,
    ) -> None:
        """INSERT an edge (edges are immutable, skip on conflict)."""
        if self._pool is None:
            return
        async with self._pool.acquire() as conn:
            await conn.execute(
                """
                INSERT INTO kg_edges (id, focus_id, from_node_id, to_node_id,
                    relationship_type, label, confidence_score, provenance_type, provenance_id)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                ON CONFLICT (id) DO NOTHING
                """,
                id, focus_id, from_node_id, to_node_id,
                relationship_type, label, confidence_score, provenance_type, provenance_id,
            )

    async def load_nodes(self, focus_id: str) -> list[dict]:
        """SELECT all nodes for a focus."""
        if self._pool is None:
            return []
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                "SELECT * FROM kg_nodes WHERE focus_id = $1 ORDER BY created_at", focus_id
            )
            return [dict(r) for r in rows]

    async def load_edges(self, focus_id: str) -> list[dict]:
        """SELECT all edges for a focus."""
        if self._pool is None:
            return []
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                "SELECT * FROM kg_edges WHERE focus_id = $1 ORDER BY created_at", focus_id
            )
            return [dict(r) for r in rows]

    async def delete_node(self, node_id: str) -> None:
        """DELETE a node (cascades to edges via FK)."""
        if self._pool is None:
            return
        async with self._pool.acquire() as conn:
            await conn.execute("DELETE FROM kg_nodes WHERE id = $1", node_id)

    # ── Activity log ──

    async def log_activity(
        self,
        focus_id: str,
        kind: str,
        message: str,
        detail: dict | None = None,
        cycle_id: int | None = None,
    ) -> str:
        """INSERT an engine activity log entry. Returns the activity ID."""
        if self._pool is None:
            return ""
        activity_id = str(uuid.uuid4())
        detail_json = json.dumps(detail or {})
        async with self._pool.acquire() as conn:
            await conn.execute(
                """
                INSERT INTO engine_activity_log (id, focus_id, kind, message, detail, cycle_id)
                VALUES ($1, $2, $3, $4, $5::jsonb, $6)
                """,
                activity_id, focus_id, kind, message, detail_json, cycle_id,
            )
        return activity_id

    async def list_activities(
        self, focus_id: str, limit: int = 50, offset: int = 0
    ) -> list[dict]:
        """SELECT activity log entries, newest first."""
        if self._pool is None:
            return []
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM engine_activity_log
                WHERE focus_id = $1
                ORDER BY created_at DESC
                LIMIT $2 OFFSET $3
                """,
                focus_id, limit, offset,
            )
            return [dict(r) for r in rows]

    async def list_review_items(self, focus_id: str) -> list[dict]:
        """SELECT engine-created nodes not yet reviewed."""
        if self._pool is None:
            return []
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM kg_nodes
                WHERE focus_id = $1
                  AND provenance_type = 'engine'
                  AND (metadata->>'reviewed')::boolean IS NOT TRUE
                ORDER BY created_at DESC
                """,
                focus_id,
            )
            return [dict(r) for r in rows]

    async def mark_reviewed(self, node_id: str, accepted: bool) -> None:
        """Mark an engine-created node as reviewed (accept) or delete it (reject)."""
        if self._pool is None:
            return
        if accepted:
            async with self._pool.acquire() as conn:
                await conn.execute(
                    """
                    UPDATE kg_nodes
                    SET metadata = metadata || '{"reviewed": true}'::jsonb,
                        updated_at = NOW()
                    WHERE id = $1
                    """,
                    node_id,
                )
        else:
            await self.delete_node(node_id)
```

## Step 2: Create engine_activity_log migration

Create `engine/src/migrations/006_engine_activity_log.sql`:

```sql
-- Engine activity log table
-- Migration: 006_engine_activity_log

CREATE TABLE IF NOT EXISTS engine_activity_log (
    id              TEXT        PRIMARY KEY,
    focus_id        TEXT        NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    kind            TEXT        NOT NULL,
    message         TEXT        NOT NULL,
    detail          JSONB       NOT NULL DEFAULT '{}'::jsonb,
    cycle_id        INTEGER,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_engine_activity_log_focus_id ON engine_activity_log(focus_id);
CREATE INDEX IF NOT EXISTS idx_engine_activity_log_created_at ON engine_activity_log(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_engine_activity_log_kind ON engine_activity_log(kind);
```

## Step 3: Modify ResearcherEngine constructor

In `engine/src/orchestrator/researcher_engine.py`, update the constructor to accept `kg_repo` and `focus_id`:

Find:
```python
    def __init__(self, workspace_id: str, poll_interval: int = 300):
        self.workspace_id = workspace_id
        self.poll_interval = poll_interval  # seconds between cycles
        self.state = EngineState.ACTIVE
        self._task: asyncio.Task | None = None
        self._event_queue: asyncio.Queue[dict] = asyncio.Queue()
        self._knowledge_graph: dict = {
            "claims": [], "evidence": [], "sources": [], "connections": []
        }
```

Replace with:
```python
    def __init__(self, workspace_id: str, poll_interval: int = 300,
                 kg_repo: "KgRepository | None" = None, focus_id: str | None = None):
        self.workspace_id = workspace_id
        self.focus_id = focus_id or workspace_id
        self.poll_interval = poll_interval  # seconds between cycles
        self.state = EngineState.ACTIVE
        self._task: asyncio.Task | None = None
        self._event_queue: asyncio.Queue[dict] = asyncio.Queue()
        self._kg_repo = kg_repo
        self._knowledge_graph: dict = {
            "claims": [], "evidence": [], "sources": [], "connections": []
        }
```

## Step 4: Add KG load on start

In `researcher_engine.py`, update the `start` method. Find:

```python
    def start(self, initial_kg: dict | None = None, initial_model: dict | None = None):
        """Start the autonomous loop as a background task."""
        if initial_kg:
            self._knowledge_graph = initial_kg
```

Replace with:
```python
    def start(self, initial_kg: dict | None = None, initial_model: dict | None = None):
        """Start the autonomous loop as a background task."""
        if initial_kg:
            self._knowledge_graph = initial_kg
        # Schedule KG load from Postgres if repo available and no initial KG provided
        if self._kg_repo and not initial_kg:
            asyncio.create_task(self._load_kg_from_db())
```

Add the `_load_kg_from_db` method after `_emit`:

```python
    async def _load_kg_from_db(self):
        """Load existing KG from Postgres on startup."""
        if not self._kg_repo:
            return
        try:
            nodes = await self._kg_repo.load_nodes(self.focus_id)
            edges = await self._kg_repo.load_edges(self.focus_id)
            # Convert DB rows to in-memory format
            claims = [n for n in nodes if n.get("node_type") == "claim"]
            sources = [n for n in nodes if n.get("node_type") == "source"]
            evidence = [n for n in nodes if n.get("node_type") not in ("claim", "source")]
            self._knowledge_graph = {
                "claims": [{"id": c["id"], "text": c["label"], "confidence": c.get("confidence_score", 0.5), "evidence": []} for c in claims],
                "evidence": [{"id": e["id"], "text": e["label"]} for e in evidence],
                "sources": [{"id": s["id"], "title": s["label"], "url": s.get("display_name", "")} for s in sources],
                "connections": [{"from": e["from_node_id"], "to": e["to_node_id"], "type": e.get("relationship_type", "")} for e in edges],
            }
            logger.info("Loaded %d nodes, %d edges from DB for focus %s", len(nodes), len(edges), self.focus_id)
        except Exception as e:
            logger.error("Failed to load KG from DB: %s", e)
```

## Step 5: Add KG write-back after _apply_updates

In `researcher_engine.py`, at the end of the `_apply_updates` method, after `await self._update_working_model_summary()`, add:

```python
        # Persist to Postgres
        await self._persist_kg_to_db()
```

Add the `_persist_kg_to_db` method:

```python
    async def _persist_kg_to_db(self):
        """Write new/changed KG data to Postgres after each cycle."""
        if not self._kg_repo:
            return
        try:
            cycle_id = self._cycle_count

            # Persist claims as nodes
            for claim in self._knowledge_graph.get("claims", []):
                await self._kg_repo.upsert_node(
                    id=claim.get("id", str(uuid.uuid4())),
                    focus_id=self.focus_id,
                    label=claim.get("text", ""),
                    node_type="claim",
                    confidence_score=claim.get("confidence", 0.5),
                    provenance_type="engine",
                    provenance_id=str(cycle_id),
                )

            # Persist sources as nodes
            for source in self._knowledge_graph.get("sources", []):
                await self._kg_repo.upsert_node(
                    id=source.get("id", str(uuid.uuid4())),
                    focus_id=self.focus_id,
                    label=source.get("title", ""),
                    node_type="source",
                    display_name=source.get("url", ""),
                    provenance_type="engine",
                    provenance_id=str(cycle_id),
                )

            # Persist connections as edges
            for conn in self._knowledge_graph.get("connections", []):
                await self._kg_repo.upsert_edge(
                    id=str(uuid.uuid4()),
                    focus_id=self.focus_id,
                    from_node_id=conn.get("from", ""),
                    to_node_id=conn.get("to", ""),
                    relationship_type=conn.get("type", "related"),
                    provenance_type="engine",
                    provenance_id=str(cycle_id),
                )

            # Log activity
            await self._kg_repo.log_activity(
                focus_id=self.focus_id,
                kind="cycle_complete",
                message=f"Cycle {cycle_id}: {len(self._knowledge_graph.get('claims', []))} claims, "
                        f"{len(self._knowledge_graph.get('sources', []))} sources",
                detail={"cycle": cycle_id, "working_model": self._working_model},
                cycle_id=cycle_id,
            )
        except Exception as e:
            logger.error("Failed to persist KG to DB: %s", e)
```

## Step 6: Add flush on stop

In `researcher_engine.py`, update the `stop` method. Find:

```python
    def stop(self):
        """Stop and mark complete."""
        self.state = EngineState.COMPLETE
        if self._task and not self._task.done():
            self._task.cancel()
```

Replace with:
```python
    def stop(self):
        """Stop and mark complete."""
        self.state = EngineState.COMPLETE
        if self._task and not self._task.done():
            self._task.cancel()
        # Flush final KG state to DB
        if self._kg_repo:
            asyncio.create_task(self._persist_kg_to_db())
```

## Step 7: Update EngineRegistry and API

In `engine/src/orchestrator/engine_registry.py`, update the `start` method signature to accept `kg_repo` and `focus_id`:

Find:
```python
    @classmethod
    def start(cls, workspace_id: str, initial_kg: dict | None = None,
              initial_model: dict | None = None, poll_interval: int = 300) -> ResearcherEngine:
        """Start a new engine for a workspace."""
        if workspace_id in cls._engines:
            existing = cls._engines[workspace_id]
            if existing.state == EngineState.ACTIVE:
                return existing  # Already running
            # Stopped/paused -- create new
        engine = ResearcherEngine(workspace_id, poll_interval)
```

Replace with:
```python
    @classmethod
    def start(cls, workspace_id: str, initial_kg: dict | None = None,
              initial_model: dict | None = None, poll_interval: int = 300,
              kg_repo=None, focus_id: str | None = None) -> ResearcherEngine:
        """Start a new engine for a workspace."""
        if workspace_id in cls._engines:
            existing = cls._engines[workspace_id]
            if existing.state == EngineState.ACTIVE:
                return existing  # Already running
            # Stopped/paused -- create new
        engine = ResearcherEngine(workspace_id, poll_interval, kg_repo=kg_repo, focus_id=focus_id)
```

In `engine/src/api/investigation_engine.py`, update `start_engine` to instantiate `KgRepository` and pass it. Add at the top:

```python
from ..db import get_pool
from ..repositories.kg_repo import KgRepository
```

Update the `start_engine` function to pass repos:

```python
@router.post("/{workspace_id}/start")
async def start_engine(workspace_id: str, request: StartEngineRequest):
    """Start a researcher engine for an investigation workspace."""
    pool = get_pool()
    kg_repo = KgRepository(pool) if pool else None
    engine = EngineRegistry.start(
        workspace_id,
        initial_kg=request.initial_kg,
        initial_model=request.initial_model,
        poll_interval=request.poll_interval,
        kg_repo=kg_repo,
        focus_id=workspace_id,
    )
    return {"status": "started", "workspace_id": workspace_id}
```

## What NOT to Do

- Do NOT remove the in-memory KG — it is still the hot path; DB is the durable backing store
- Do NOT change the KG dict structure (claims/evidence/sources/connections) — only add persistence
- Do NOT modify `005_kg_tables.sql` — the schema is fixed
- Do NOT add `user_id` to `engine_activity_log` — it is scoped by `focus_id` which is already user-scoped
- Do NOT block the engine loop waiting for DB writes — use fire-and-forget or handle errors gracefully
- Do NOT import `KgRepository` at module level in `researcher_engine.py` — use string annotation to avoid circular imports

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
# Check new files exist
test -f engine/src/repositories/kg_repo.py && echo "OK: kg_repo.py"
test -f engine/src/migrations/006_engine_activity_log.sql && echo "OK: migration"
# Check constructor signature
grep "kg_repo" engine/src/orchestrator/researcher_engine.py
grep "focus_id" engine/src/orchestrator/researcher_engine.py
# Check API passes repo
grep "KgRepository" engine/src/api/investigation_engine.py
# Check activity log migration
grep -c "CREATE TABLE IF NOT EXISTS" engine/src/migrations/006_engine_activity_log.sql
# Expected: 1
grep -c "CREATE INDEX IF NOT EXISTS" engine/src/migrations/006_engine_activity_log.sql
# Expected: 3
```
