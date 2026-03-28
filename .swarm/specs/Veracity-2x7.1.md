# Python Project Structure: engine/ Directory, pyproject.toml, Dockerfile, FastAPI Health Endpoint

## Bead: Veracity-2x7.1

## Goal
Create the skeleton Python project for the investigation engine. This is the foundation that all other Python beads build on. No Cognee yet — just a clean project that builds, runs in Docker, and serves a health endpoint.

## Files to Create

### `engine/pyproject.toml`
```toml
[project]
name = "veracity-investigation-engine"
version = "0.1.0"
description = "Veracity Investigation Engine — AI-powered research analysis"
requires-python = ">=3.11"
dependencies = [
    "fastapi>=0.115.0",
    "uvicorn[standard]>=0.34.0",
    "pydantic>=2.10.0",
    "httpx>=0.28.0",
]

[project.optional-dependencies]
dev = [
    "pytest>=8.0",
    "pytest-asyncio>=0.24",
    "ruff>=0.8.0",
]

[build-system]
requires = ["hatchling"]
build-backend = "hatchling.build"

[tool.ruff]
target-version = "py311"
line-length = 100

[tool.ruff.lint]
select = ["E", "F", "I", "UP", "B", "SIM"]

[tool.pytest.ini_options]
asyncio_mode = "auto"
```

### `engine/Dockerfile`
```dockerfile
FROM python:3.11-slim AS base

WORKDIR /app

# Install system dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential \
    && rm -rf /var/lib/apt/lists/*

# Install Python dependencies
COPY pyproject.toml .
RUN pip install --no-cache-dir -e ".[dev]"

# Copy source
COPY src/ src/

EXPOSE 8000

CMD ["uvicorn", "src.main:app", "--host", "0.0.0.0", "--port", "8000"]
```

### `engine/src/__init__.py`
```python
"""Veracity Investigation Engine."""
```

### `engine/src/main.py`
```python
"""FastAPI application entry point."""
from fastapi import FastAPI
from .api import router as api_router

app = FastAPI(
    title="Veracity Investigation Engine",
    version="0.1.0",
    description="AI-powered investigation and evidence analysis",
)

app.include_router(api_router, prefix="/api/v1")


@app.get("/health")
async def health() -> dict:
    """Health check endpoint."""
    return {"status": "ok", "service": "investigation-engine"}
```

### `engine/src/api.py`
```python
"""API routes for the investigation engine."""
from fastapi import APIRouter

router = APIRouter()


@router.post("/investigate")
async def start_investigation():
    """Start a new investigation. Placeholder — implemented in Veracity-9vp."""
    return {"status": "not_implemented"}
```

### `engine/src/config.py`
```python
"""Configuration loaded from environment variables."""
from pydantic_settings import BaseSettings


class Settings(BaseSettings):
    """Application settings from environment."""

    # Server
    host: str = "0.0.0.0"
    port: int = 8000

    # Database URLs (populated later by Veracity-2x7.3)
    postgres_url: str = ""
    neo4j_url: str = ""
    neo4j_user: str = "neo4j"
    neo4j_password: str = ""
    lancedb_path: str = "/app/data/lancedb"

    # LLM (populated later by Veracity-9vp)
    llm_api_key: str = ""
    llm_model: str = "gpt-4o-mini"

    model_config = {"env_prefix": "VERACITY_"}


settings = Settings()
```

### Directory structure
```
engine/
├── pyproject.toml
├── Dockerfile
└── src/
    ├── __init__.py
    ├── main.py
    ├── api.py
    ├── config.py
    ├── models/          # created empty, populated by Veracity-8e3
    │   └── __init__.py
    ├── agents/          # created empty, populated by Veracity-2ou, Veracity-b7s
    │   └── __init__.py
    └── orchestrator/    # created empty, populated by Veracity-9vp
        └── __init__.py
```

## Requirements
1. All empty `__init__.py` files must exist so Python can import from those packages
2. The Dockerfile must build successfully: `docker build -t veracity-engine engine/`
3. The FastAPI app must start and respond to `GET /health` with `{"status": "ok", "service": "investigation-engine"}`
4. Add `pydantic-settings` to dependencies (for `BaseSettings`)
5. No Cognee dependency yet — that comes in Veracity-2x7.3

## Acceptance Criteria
- [ ] `engine/` directory exists with all listed files
- [ ] `docker build -t veracity-engine engine/` succeeds
- [ ] Container starts: `docker run -p 8000:8000 veracity-engine`
- [ ] `curl http://localhost:8000/health` returns `{"status":"ok","service":"investigation-engine"}`
- [ ] `curl http://localhost:8000/api/v1/investigate` returns `{"status":"not_implemented"}`
- [ ] `ruff check engine/src/` passes with no errors
- [ ] Empty `__init__.py` files exist in `models/`, `agents/`, `orchestrator/`

## Reference
See `docs/0014-investigation-engine-cognee.md` section 1 for the service architecture.
