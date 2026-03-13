"""Cognee knowledge engine initialization and operations."""
import logging

import cognee
from cognee.api import cognify as cognee_cognify
from cognee.api import add as cognee_add
from cognee.api import search as cognee_search
from cognee.shared.settings import config as cognee_config

from ..config import settings

logger = logging.getLogger(__name__)


async def init_cognee() -> None:
    """Initialize Cognee with configured stores.

    Call this once at application startup (in FastAPI lifespan).
    """
    # Configure graph store (Neo4j)
    cognee_config.set_graph_db_config({
        "graph_database_provider": "neo4j",
        "graph_database_url": settings.neo4j_url,
        "graph_database_username": settings.neo4j_user,
        "graph_database_password": settings.neo4j_password,
    })

    # Configure vector store (LanceDB)
    cognee_config.set_vector_db_config({
        "vector_db_provider": "lancedb",
        "vector_db_url": settings.lancedb_path,
    })

    # Configure relational store (PostgreSQL)
    cognee_config.set_relational_db_config({
        "db_provider": "postgres",
        "db_url": settings.postgres_url,
    })

    logger.info("Cognee initialized with configured stores")


async def add_content(text: str, dataset_name: str = "default") -> None:
    """Add text content to Cognee for processing."""
    await cognee_add(text, dataset_name=dataset_name)
    logger.info(f"Added content to dataset: {dataset_name}")


async def cognify(dataset_name: str = "default") -> None:
    """Run Cognee's cognify pipeline to extract entities and relationships."""
    await cognee_cognify(dataset_name=dataset_name)
    logger.info(f"Cognified dataset: {dataset_name}")


async def search_knowledge(query: str, dataset_name: str = "default") -> list:
    """Search the knowledge graph using Cognee's hybrid search."""
    results = await cognee_search(query, dataset_name=dataset_name)
    logger.info(f"Search completed for query: {query}, found {len(results)} results")
    return results


async def reset_dataset(dataset_name: str = "default") -> None:
    """Reset a dataset (useful for testing)."""
    from cognee.api import delete as cognee_delete
    await cognee_delete(dataset_name=dataset_name)
    logger.info(f"Reset dataset: {dataset_name}")
