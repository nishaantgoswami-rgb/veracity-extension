# FastAPI lifespan DB wiring

## Bead: Veracity-tmgh.7

## Description

Modify engine/src/main.py lifespan to: init asyncpg pool if postgres_url is set, create InquiryRepository and InvestigationRepository, pass InvestigationRepository to InvestigationStore, expose inquiry_repo on api module. Call close_db on shutdown.

## Files

- `engine/src/main.py` — MODIFY: add DB initialization to lifespan

## Details

### Changes to lifespan

```python
from .db import init_db, close_db
from .repositories import InquiryRepository, InvestigationRepository

@asynccontextmanager
async def lifespan(app: FastAPI):
    # ... existing cognee init ...

    # Initialize Postgres connection pool
    pool = None
    if settings.postgres_url:
        try:
            pool = await init_db(settings.postgres_url)
            logger.info("Postgres connection pool initialized")
        except Exception:
            logger.warning("Failed to initialize Postgres — running without persistence", exc_info=True)

    # Create repositories (None if no pool)
    inv_repo = InvestigationRepository(pool) if pool else None
    inq_repo = InquiryRepository(pool) if pool else None

    # Wire into investigation API module
    import engine.src.api as api_module
    api_module.store = InvestigationStore(repo=inv_repo)
    api_module.runner = InvestigationRunner()

    # Wire into inquiry API module
    import engine.src.api.inquiry as inquiry_module
    inquiry_module.inquiry_repo = inq_repo

    yield

    # Shutdown
    await close_db()
```

**CRITICAL**: If `postgres_url` is empty string (default in config.py), skip DB init entirely. The system must work without Postgres for local development.

**DO NOT** break existing functionality. The investigation runner and store must still work as before — just with an optional DB backend now.

## Reference

See `engine/src/main.py` for current lifespan.
See `engine/src/config.py` for settings.postgres_url.
See `engine/src/db.py` for init_db/close_db.
See `engine/src/api/__init__.py` for how store/runner are currently assigned.
See `engine/src/api/inquiry.py` for inquiry_repo module variable.
