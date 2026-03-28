# Cognee Integration: Configure Stores, Verify add/cognify/search

## Bead: Veracity-2x7.3

## Goal
Add Cognee as a dependency, configure it to use Neo4j (graph), LanceDB (vector), and PostgreSQL (relational), and verify the full pipeline works: add content, cognify it (extract entities/relationships), and search the resulting knowledge graph.

## Files to Create
- `engine/src/knowledge/__init__.py` — knowledge engine module init
- `engine/src/knowledge/engine.py` — Cognee initialization and wrapper functions
- `engine/tests/__init__.py` — test package init
- `engine/tests/test_cognee_smoke.py` — end-to-end smoke test

## Files to Modify
- `engine/pyproject.toml` — add `cognee` dependency

## Requirements

### 1. Add Cognee Dependency

In `engine/pyproject.toml`, add to `dependencies`:
```toml
dependencies = [
    # ... existing deps ...
    "cognee>=0.1.0",
]
```

Note: Check the latest Cognee version on PyPI. The import path is `cognee`.

### 2. Knowledge Engine Wrapper (`engine/src/knowledge/engine.py`)

```python
"""Cognee knowledge engine initialization and operations."""
import cognee
from ..config import settings


async def init_cognee() -> None:
    """Initialize Cognee with configured stores.

    Call this once at application startup (in FastAPI lifespan).
    """
    # Configure graph store (Neo4j)
    cognee.config.set_graph_db_config({
        "graph_database_provider": "neo4j",
        "graph_database_url": settings.neo4j_url,
        "graph_database_username": settings.neo4j_user,
        "graph_database_password": settings.neo4j_password,
    })

    # Configure vector store (LanceDB)
    cognee.config.set_vector_db_config({
        "vector_db_provider": "lancedb",
        "vector_db_url": settings.lancedb_path,
    })

    # Configure relational store (PostgreSQL)
    cognee.config.set_relational_db_config({
        "db_provider": "postgres",
        "db_url": settings.postgres_url,
    })


async def add_content(text: str, dataset_name: str = "default") -> None:
    """Add text content to Cognee for processing."""
    await cognee.add(text, dataset_name=dataset_name)


async def cognify(dataset_name: str = "default") -> None:
    """Run Cognee's cognify pipeline to extract entities and relationships."""
    await cognee.cognify(dataset_name=dataset_name)


async def search_knowledge(query: str, dataset_name: str = "default") -> list:
    """Search the knowledge graph using Cognee's hybrid search."""
    results = await cognee.search(query, dataset_name=dataset_name)
    return results


async def reset_dataset(dataset_name: str = "default") -> None:
    """Reset a dataset (useful for testing)."""
    await cognee.prune.prune_data(dataset_name=dataset_name)
```

**IMPORTANT**: The exact Cognee API may differ from the above. Check the Cognee documentation and source code for the correct configuration API. The key functions are:
- `cognee.add()` — ingest content
- `cognee.cognify()` — extract entities/relationships
- `cognee.search()` — hybrid search
- Configuration methods for graph/vector/relational stores

Adapt the wrapper to match the actual Cognee API.

### 3. FastAPI Lifespan Integration

Update `engine/src/main.py` to initialize Cognee on startup:

```python
from contextlib import asynccontextmanager
from fastapi import FastAPI
from .knowledge.engine import init_cognee

@asynccontextmanager
async def lifespan(app: FastAPI):
    """Application lifespan: initialize Cognee on startup."""
    await init_cognee()
    yield

app = FastAPI(
    title="Veracity Investigation Engine",
    version="0.1.0",
    lifespan=lifespan,
)
```

### 4. Smoke Test (`engine/tests/test_cognee_smoke.py`)

```python
"""Smoke test: verify Cognee add/cognify/search works end-to-end."""
import pytest
from src.knowledge.engine import add_content, cognify, search_knowledge, reset_dataset


@pytest.mark.asyncio
async def test_cognee_pipeline():
    """Add content, cognify, then search should return relevant results."""
    test_dataset = "test_smoke"

    # Clean slate
    await reset_dataset(test_dataset)

    # Add test content
    await add_content(
        "The United States Congress passed the Infrastructure Investment and Jobs Act "
        "in November 2021. President Biden signed it into law on November 15, 2021. "
        "The law allocated $1.2 trillion for infrastructure projects.",
        dataset_name=test_dataset,
    )

    # Cognify (extract entities and relationships)
    await cognify(dataset_name=test_dataset)

    # Search should find relevant results
    results = await search_knowledge(
        "infrastructure spending legislation",
        dataset_name=test_dataset,
    )

    assert len(results) > 0, "Search should return at least one result"

    # Cleanup
    await reset_dataset(test_dataset)
```

### 5. Health Check Enhancement

Update the health endpoint to report Cognee status:

```python
@app.get("/health")
async def health() -> dict:
    """Health check with Cognee status."""
    cognee_ok = True
    try:
        # Quick check that Cognee is initialized
        # (implementation depends on Cognee API)
        pass
    except Exception:
        cognee_ok = False

    return {
        "status": "ok" if cognee_ok else "degraded",
        "service": "investigation-engine",
        "cognee": "connected" if cognee_ok else "disconnected",
    }
```

## Acceptance Criteria
- [ ] `cognee` is listed in `pyproject.toml` dependencies
- [ ] `engine/src/knowledge/engine.py` exists with `init_cognee`, `add_content`, `cognify`, `search_knowledge` functions
- [ ] Cognee configured to use Neo4j for graph, LanceDB for vector, PostgreSQL for relational
- [ ] FastAPI lifespan calls `init_cognee()` on startup
- [ ] Smoke test passes: content added, cognified, and searchable
- [ ] Docker container builds and starts with Cognee initialized
- [ ] Health endpoint reports Cognee connection status

## Reference
See `docs/0014-investigation-engine-cognee.md` section 3 for the Cognee integration architecture.
See Cognee documentation at https://github.com/topoteretes/cognee for the exact API.
