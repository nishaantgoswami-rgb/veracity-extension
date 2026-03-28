# DB foundation: asyncpg, pool, migration

## Bead: Veracity-tmgh.1

## Description

Add asyncpg dependency to pyproject.toml. Create engine/src/db.py with connection pool (init_db, close_db, get_pool). Create migration SQL with inquiries, inquiry_messages, and investigations tables. Migration runs on engine startup.

## Files

- `engine/pyproject.toml` — add `"asyncpg>=0.30.0"` to dependencies
- `engine/src/db.py` — NEW: connection pool management
- `engine/src/migrations/003_inquiry_tables.sql` — NEW: schema migration

## Details

### engine/src/db.py

```python
import asyncpg
from pathlib import Path

_pool: asyncpg.Pool | None = None

async def init_db(dsn: str) -> asyncpg.Pool:
    """Create connection pool and run migrations."""
    global _pool
    _pool = await asyncpg.create_pool(dsn, min_size=2, max_size=10)
    # Run migration
    migration_path = Path(__file__).parent / "migrations" / "003_inquiry_tables.sql"
    if migration_path.exists():
        async with _pool.acquire() as conn:
            await conn.execute(migration_path.read_text())
    return _pool

async def close_db():
    global _pool
    if _pool:
        await _pool.close()
        _pool = None

def get_pool() -> asyncpg.Pool:
    if _pool is None:
        raise RuntimeError("DB pool not initialized — call init_db() first")
    return _pool
```

### Migration SQL

Tables needed:

```sql
CREATE TABLE IF NOT EXISTS inquiries (
    id              TEXT        PRIMARY KEY,
    user_id         TEXT        NOT NULL,
    title           TEXT        NOT NULL DEFAULT 'New Inquiry',
    status          TEXT        NOT NULL DEFAULT 'pending',
    query           TEXT        NOT NULL,
    language        TEXT        NOT NULL DEFAULT 'en',
    response_text   TEXT,
    sources         JSONB       NOT NULL DEFAULT '[]'::jsonb,
    error_message   TEXT,
    workspace_id    UUID        REFERENCES workspaces(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_inquiries_user_id ON inquiries(user_id);
CREATE INDEX IF NOT EXISTS idx_inquiries_created_at ON inquiries(created_at DESC);

CREATE TABLE IF NOT EXISTS inquiry_messages (
    id              TEXT        PRIMARY KEY,
    inquiry_id      TEXT        NOT NULL REFERENCES inquiries(id) ON DELETE CASCADE,
    kind            TEXT        NOT NULL,
    payload         JSONB       NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_inquiry_messages_inquiry ON inquiry_messages(inquiry_id);

CREATE TABLE IF NOT EXISTS investigations (
    id              TEXT        PRIMARY KEY,
    user_id         TEXT        NOT NULL,
    query           TEXT        NOT NULL,
    depth           TEXT        NOT NULL DEFAULT 'investigation',
    status          TEXT        NOT NULL DEFAULT 'pending',
    result          JSONB,
    error_message   TEXT,
    inquiry_id      TEXT        REFERENCES inquiries(id) ON DELETE SET NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_investigations_user_id ON investigations(user_id);
CREATE INDEX IF NOT EXISTS idx_investigations_inquiry ON investigations(inquiry_id);
```

Also create `engine/src/migrations/__init__.py` (empty).

## Reference

See `engine/src/config.py` for settings (postgres_url already defined).
See `engine/pyproject.toml` for current dependencies.
