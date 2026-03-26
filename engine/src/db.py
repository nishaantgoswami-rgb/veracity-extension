"""Postgres connection pool management with asyncpg."""
from pathlib import Path

import asyncpg

_pool: asyncpg.Pool | None = None


async def init_db(dsn: str) -> asyncpg.Pool:
    """Create connection pool and run migrations."""
    global _pool
    _pool = await asyncpg.create_pool(dsn, min_size=2, max_size=10)
    # Run migrations in order
    migrations_dir = Path(__file__).parent / "migrations"
    for migration_file in sorted(migrations_dir.glob("*.sql")):
        async with _pool.acquire() as conn:
            await conn.execute(migration_file.read_text())
    return _pool


async def close_db() -> None:
    """Close the connection pool."""
    global _pool
    if _pool:
        await _pool.close()
        _pool = None


def get_pool() -> asyncpg.Pool:
    """Return the connection pool, raising if not initialized."""
    if _pool is None:
        raise RuntimeError("DB pool not initialized — call init_db() first")
    return _pool
