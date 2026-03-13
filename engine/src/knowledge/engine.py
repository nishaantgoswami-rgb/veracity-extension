"""Cognee knowledge engine initialization and operations."""
import logging

import cognee
from cognee.api import cognify as cognee_cognify
from cognee.api import add as cognee_add
from cognee.api import search as cognee_search
from cognee.api import delete as cognee_delete
from cognee.shared.settings import config as cognee_config

from ..config import settings

logger = logging.getLogger(__name__)


def _get_dataset_name(user_id: str, dataset_name: str) -> str:
    """Derive a namespaced dataset name from user_id and dataset_name.

    This ensures data isolation between users - each user's data is
    scoped to their identity as required by the architecture.
    """
    if not user_id:
        raise ValueError("user_id is required for multi-tenant data isolation")
    return f"user_{user_id}_{dataset_name}"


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


async def add_content(text: str, user_id: str, dataset_name: str) -> None:
    """Add text content to Cognee for processing.

    Args:
        text: The text content to add
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name (e.g., "default", "investigation-123")
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    await cognee_add(text, dataset_name=namespaced_dataset)
    logger.info(f"Added content to dataset: {namespaced_dataset}")


async def cognify(user_id: str, dataset_name: str) -> None:
    """Run Cognee's cognify pipeline to extract entities and relationships.

    Args:
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to cognify
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    await cognee_cognify(dataset_name=namespaced_dataset)
    logger.info(f"Cognified dataset: {namespaced_dataset}")


async def search_knowledge(query: str, user_id: str, dataset_name: str) -> list:
    """Search the knowledge graph using Cognee's hybrid search.

    Args:
        query: The search query
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to search in
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    results = await cognee_search(query, dataset_name=namespaced_dataset)
    logger.info(f"Search completed for query: {query}, found {len(results)} results")
    return results


async def reset_dataset(user_id: str, dataset_name: str) -> None:
    """Reset a dataset (useful for testing).

    Args:
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to reset
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    await cognee_delete(dataset_name=namespaced_dataset)
    logger.info(f"Reset dataset: {namespaced_dataset}")
