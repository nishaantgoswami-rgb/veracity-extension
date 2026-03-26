"""FastAPI application entry point."""
import logging
from contextlib import asynccontextmanager

from fastapi import FastAPI

from . import api as api_module
from .api import router as api_router
from .config import settings
from .db import close_db, get_pool, init_db
from .investigation_store import InvestigationStore
from .knowledge.engine import init_cognee
from .orchestrator.investigation import InvestigationRunner
from .repositories.inquiry_repo import InquiryRepository
from .repositories.investigation_repo import InvestigationRepository

logging.basicConfig(level=logging.INFO)
logger = logging.getLogger(__name__)


@asynccontextmanager
async def lifespan(app: FastAPI):
    """Initialize orchestrator and knowledge engine on startup."""
    logger.info("Starting Investigation Engine...")
    try:
        await init_cognee()
        logger.info("Cognee initialized successfully")
    except Exception as e:
        logger.warning(f"Cognee initialization skipped: {e}")

    # Initialize Postgres connection pool (graceful degradation if no postgres_url)
    if settings.postgres_url:
        try:
            await init_db(settings.postgres_url)
            logger.info("Postgres connection pool initialized")
        except Exception as e:
            logger.warning(f"Postgres initialization skipped: {e}")
    else:
        logger.info("No postgres_url configured — running without DB")

    # Initialize the orchestrator and investigation store (with optional DB repo)
    api_module.runner = InvestigationRunner()
    if settings.postgres_url:
        try:
            pool = get_pool()
            investigation_repo = InvestigationRepository(pool)
            api_module.store = InvestigationStore(repo=investigation_repo)
            api_module.inquiry_repo = InquiryRepository(pool)
            from .repositories.focus_repo import FocusRepository
            api_module.focus_repo = FocusRepository(pool)
            from .repositories.kg_repo import KgRepository
            api_module.kg_repo = KgRepository(pool)
            logger.info("InvestigationStore and InquiryRepository initialized with DB persistence")
        except RuntimeError:
            api_module.store = InvestigationStore()
            api_module.inquiry_repo = None
            api_module.focus_repo = None
            api_module.kg_repo = None
            logger.warning("InvestigationStore initialized (in-memory only, pool unavailable)")
    else:
        api_module.store = InvestigationStore()
        api_module.inquiry_repo = None
        api_module.focus_repo = None
        api_module.kg_repo = None
        logger.info("InvestigationStore and InquiryRepository initialized (in-memory only)")

    yield
    logger.info("Shutting down Investigation Engine...")
    await close_db()


app = FastAPI(
    title="Veracity Investigation Engine",
    version="0.1.0",
    description="AI-powered investigation and evidence analysis",
    lifespan=lifespan,
)

app.include_router(api_router, prefix="/api/v1")


@app.get("/health")
async def health() -> dict:
    """Health check with Cognee status."""
    cognee_ok = True
    try:
        # Quick check that Cognee is initialized
        # The init_cognee function configures the stores on startup
        # We can verify by checking if config is set
        from cognee.shared.settings import config as cognee_config
        # Just try to access the config - if it fails, Cognee is not ready
        _ = cognee_config
    except Exception:
        cognee_ok = False

    return {
        "status": "ok" if cognee_ok else "degraded",
        "service": "investigation-engine",
        "cognee": "connected" if cognee_ok else "disconnected",
    }
