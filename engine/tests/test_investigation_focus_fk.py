"""Regression tests for C1 (Veracity-q4pj).

The investigation engine keys kg_nodes/kg_edges by the workspace_id, and those
tables FK to focuses(id). Before the fix, no focuses row was ever created for an
investigation, so every KG write violated the foreign key and the engine persisted
nothing. These tests pin the fix: a backing focuses row is ensured (idempotently)
before the engine starts, keyed by workspace_id.
"""

import os

import pytest

from src.repositories.focus_repo import FocusRepository
from src.repositories.kg_repo import KgRepository

# The start_engine handler lives under the src.api package, whose __init__ eagerly
# imports the cognee/knowledge stack. When the installed cognee version is API-
# incompatible (a pre-existing, environment-level breakage), that import fails and
# the whole src.api package is un-importable. Guard it so the repository-level
# regression test below still collects and runs; the wiring tests skip with a clear
# reason instead of erroring out the entire module.
try:
    from src.api import investigation_engine
    from src.api.investigation_engine import StartEngineRequest, start_engine

    _API_IMPORT_ERROR: Exception | None = None
except Exception as exc:  # noqa: BLE001 - env-dependent broken transitive dep
    investigation_engine = None
    StartEngineRequest = None
    start_engine = None
    _API_IMPORT_ERROR = exc

_requires_api = pytest.mark.skipif(
    _API_IMPORT_ERROR is not None,
    reason=f"src.api un-importable (pre-existing cognee dependency break): {_API_IMPORT_ERROR}",
)


class _FakeConn:
    def __init__(self, log: list) -> None:
        self._log = log

    async def execute(self, sql: str, *args: object) -> str:
        # Normalize whitespace so assertions are robust to formatting.
        self._log.append((" ".join(sql.split()), args))
        return "INSERT 0 1"


class _FakeAcquire:
    def __init__(self, conn: _FakeConn) -> None:
        self._conn = conn

    async def __aenter__(self) -> _FakeConn:
        return self._conn

    async def __aexit__(self, *exc: object) -> bool:
        return False


class _FakePool:
    """Minimal asyncpg.Pool stand-in that records executed statements."""

    def __init__(self) -> None:
        self.log: list = []

    def acquire(self) -> _FakeAcquire:
        return _FakeAcquire(_FakeConn(self.log))


@pytest.mark.asyncio
async def test_ensure_focus_emits_idempotent_insert_keyed_by_id() -> None:
    pool = _FakePool()
    repo = FocusRepository(pool)

    await repo.ensure_focus(
        focus_id="ws-uuid-123",
        user_id="user-1",
        type="investigation",
        title="My Investigation",
    )

    assert len(pool.log) == 1
    sql, args = pool.log[0]
    assert "INSERT INTO focuses" in sql
    assert "ON CONFLICT (id) DO NOTHING" in sql  # idempotent, never clobbers
    assert args == ("ws-uuid-123", "user-1", "investigation", "My Investigation")


@_requires_api
@pytest.mark.asyncio
async def test_start_engine_ensures_backing_focus_before_starting(monkeypatch) -> None:
    pool = _FakePool()
    started: dict = {}

    def fake_get_pool() -> _FakePool:
        return pool

    def fake_start(workspace_id: str, **kwargs: object):
        # The backing focuses row MUST already be persisted by the time the engine
        # starts, otherwise the first KG write will violate the FK.
        assert any("INSERT INTO focuses" in sql for sql, _ in pool.log), (
            "focuses row must be ensured before EngineRegistry.start"
        )
        started["workspace_id"] = workspace_id
        started["kwargs"] = kwargs
        return None

    monkeypatch.setattr(investigation_engine, "get_pool", fake_get_pool)
    monkeypatch.setattr(investigation_engine.EngineRegistry, "start", staticmethod(fake_start))

    result = await start_engine(
        workspace_id="ws-uuid-123",
        request=StartEngineRequest(workspace_id="ws-uuid-123"),
        x_user_id="user-1",
    )

    assert result == {"status": "started", "workspace_id": "ws-uuid-123"}
    # The engine is keyed by the workspace_id as its focus_id (C1 unification).
    assert started["workspace_id"] == "ws-uuid-123"
    assert started["kwargs"]["focus_id"] == "ws-uuid-123"
    assert started["kwargs"]["user_id"] == "user-1"
    # And the backing focuses row was written keyed by that same id.
    focus_inserts = [a for sql, a in pool.log if "INSERT INTO focuses" in sql]
    assert focus_inserts and focus_inserts[0][0] == "ws-uuid-123"


@_requires_api
@pytest.mark.asyncio
async def test_start_engine_degrades_gracefully_without_db(monkeypatch) -> None:
    """If the pool is not initialized, start still succeeds (no persistence)."""
    started: dict = {}

    def fake_get_pool():
        raise RuntimeError("pool not initialized")

    def fake_start(workspace_id: str, **kwargs: object):
        started["kwargs"] = kwargs
        return None

    monkeypatch.setattr(investigation_engine, "get_pool", fake_get_pool)
    monkeypatch.setattr(investigation_engine.EngineRegistry, "start", staticmethod(fake_start))

    result = await start_engine(
        workspace_id="ws-uuid-123",
        request=StartEngineRequest(workspace_id="ws-uuid-123"),
        x_user_id="user-1",
    )

    assert result == {"status": "started", "workspace_id": "ws-uuid-123"}
    assert started["kwargs"]["kg_repo"] is None  # ran without persistence


# ── Live-DB integration: prove the FK violation without the fix, success with it ──

_TEST_DB = os.environ.get("TEST_DATABASE_URL")

_FOCUSES_DDL = """
CREATE TABLE {schema}.focuses (
    id              TEXT        PRIMARY KEY,
    user_id         TEXT        NOT NULL,
    type            TEXT        NOT NULL CHECK (type IN ('research', 'investigation')),
    title           TEXT        NOT NULL DEFAULT 'Untitled Focus',
    focus_statement TEXT,
    status          TEXT        NOT NULL DEFAULT 'active',
    engine_status   TEXT        DEFAULT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
)
"""

_NODE_TYPES = "'entity','concept','claim','source','event'"
_PROV_TYPES = "'inquiry','engine','user'"
_KG_NODES_DDL = f"""
CREATE TABLE {{schema}}.kg_nodes (
    id TEXT PRIMARY KEY,
    focus_id TEXT NOT NULL REFERENCES {{schema}}.focuses(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    node_type TEXT NOT NULL CHECK (node_type IN ({_NODE_TYPES})),
    display_name TEXT,
    confidence_score REAL NOT NULL DEFAULT 0.5,
    confidence_level TEXT NOT NULL DEFAULT 'low',
    provenance_type TEXT NOT NULL CHECK (provenance_type IN ({_PROV_TYPES})),
    provenance_id TEXT,
    metadata JSONB NOT NULL DEFAULT '{{{{}}}}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
)
"""


@pytest.mark.skipif(
    not _TEST_DB,
    reason="set TEST_DATABASE_URL to run the live-Postgres FK round-trip test",
)
@pytest.mark.asyncio
async def test_kg_persist_reload_roundtrip_against_postgres() -> None:
    import asyncpg

    schema = "c1_regression_test"
    workspace_id = "ws-uuid-c1-roundtrip"

    admin = await asyncpg.connect(_TEST_DB)
    try:
        await admin.execute(f"DROP SCHEMA IF EXISTS {schema} CASCADE")
        await admin.execute(f"CREATE SCHEMA {schema}")
        await admin.execute(_FOCUSES_DDL.format(schema=schema))
        await admin.execute(_KG_NODES_DDL.format(schema=schema))
    finally:
        await admin.close()

    pool = await asyncpg.create_pool(_TEST_DB, server_settings={"search_path": schema})
    try:
        kg = KgRepository(pool)
        focuses = FocusRepository(pool)

        # Without a backing focuses row, persisting a KG node violates the FK.
        # This is exactly the C1 production failure.
        with pytest.raises(asyncpg.ForeignKeyViolationError):
            await kg.upsert_node(id="kgn_c1", focus_id=workspace_id, label="x", node_type="claim")

        # The fix: ensure the backing focuses row, then the same write succeeds.
        await focuses.ensure_focus(
            focus_id=workspace_id, user_id="u1", type="investigation", title="T"
        )
        await kg.upsert_node(
            id="kgn_c1", focus_id=workspace_id, label="Hello KG", node_type="claim"
        )

        # And it reloads (full investigation persist→reload cycle).
        nodes = await kg.load_nodes(workspace_id)
        assert any(n["id"] == "kgn_c1" and n["label"] == "Hello KG" for n in nodes)
    finally:
        await pool.close()
        admin = await asyncpg.connect(_TEST_DB)
        try:
            await admin.execute(f"DROP SCHEMA IF EXISTS {schema} CASCADE")
        finally:
            await admin.close()
