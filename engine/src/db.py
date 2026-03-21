"""Postgres connection pool management with asyncpg."""
import logging
from pathlib import Path

import asyncpg

logger = logging.getLogger(__name__)

_pool: asyncpg.Pool | None = None


async def init_db(dsn: str) -> asyncpg.Pool:
    """Create connection pool and run migrations."""
    global _pool
    logger.info("Initializing Postgres connection pool...")
    _pool = await asyncpg.create_pool(dsn, min_size=2, max_size=10)
    logger.info("Postgres pool created")

    # Run migrations
    migration_path = Path(__file__).parent / "migrations" / "003_inquiry_tables.sql"
    if migration_path.exists():
        async with _pool.acquire() as conn:
            migration_sql = migration_path.read_text()
            logger.info(f"Running migration: {migration_path.name}")
            await conn.execute(migration_sql)
            logger.info("Migration completed successfully")
    else:
        logger.warning(f"Migration file not found: {migration_path}")

    return _pool


async def close_db() -> None:
    """Close the connection pool."""
    global _pool
    if _pool is not None:
        await _pool.close()
        _pool = None
        logger.info("Postgres pool closed")


def get_pool() -> asyncpg.Pool:
    """Get the connection pool. Raises RuntimeError if not initialized."""
    if _pool is None:
        raise RuntimeError("DB pool not initialized — call init_db() first")
    return _pool
