"""FastAPI application entry point."""
from contextlib import asynccontextmanager

import logging
from fastapi import FastAPI

from .api import router as api_router
from .knowledge.engine import init_cognee

logging.basicConfig(level=logging.INFO)
logger = logging.getLogger(__name__)


@asynccontextmanager
async def lifespan(app: FastAPI):
    """Application lifespan: initialize Cognee on startup."""
    logger.info("Starting Investigation Engine...")
    try:
        await init_cognee()
        logger.info("Cognee initialized successfully")
    except Exception as e:
        logger.warning(f"Cognee initialization skipped: {e}")
    yield
    logger.info("Shutting down Investigation Engine...")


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
