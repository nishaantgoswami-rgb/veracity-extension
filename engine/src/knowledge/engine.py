"""Cognee knowledge engine initialization and operations."""
import logging

import cognee
from cognee_community_hybrid_adapter_falkor import register as _register_falkor  # noqa: F401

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
    # Configure graph store (FalkorDB)
    cognee.config.set_graph_db_config({
        "graph_database_provider": "falkor",
        "graph_database_url": settings.falkordb_host,
        "graph_database_port": settings.falkordb_port,
    })

    # Configure vector store (LanceDB)
    cognee.config.set_vector_db_config({
        "vector_db_provider": "lancedb",
        "vector_db_url": settings.lancedb_path,
    })

    # Relational store: Cognee uses SQLite by default, which is sufficient.
    # PostgreSQL can be configured later if needed for production scale.

    logger.info("Cognee initialized with FalkorDB graph + LanceDB vector stores")


async def add_content(text: str, user_id: str, dataset_name: str) -> None:
    """Add text content to Cognee for processing.

    Args:
        text: The text content to add
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name (e.g., "default", "investigation-123")
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    await cognee.add(text, dataset_name=namespaced_dataset)
    logger.info(f"Added content to dataset: {namespaced_dataset}")


async def cognify(user_id: str, dataset_name: str) -> None:
    """Run Cognee's cognify pipeline to extract entities and relationships.

    Args:
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to cognify
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    await cognee.cognify(dataset_name=namespaced_dataset)
    logger.info(f"Cognified dataset: {namespaced_dataset}")


async def search_knowledge(query: str, user_id: str, dataset_name: str) -> list:
    """Search the knowledge graph using Cognee's hybrid search.

    Args:
        query: The search query
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to search in
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    results = await cognee.search(query, dataset_name=namespaced_dataset)
    logger.info(f"Search completed for query: {query}, found {len(results)} results")
    return results


async def reset_dataset(user_id: str, dataset_name: str) -> None:
    """Reset a dataset (useful for testing).

    Args:
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to reset
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    await cognee.delete(dataset_name=namespaced_dataset)
    logger.info(f"Reset dataset: {namespaced_dataset}")
