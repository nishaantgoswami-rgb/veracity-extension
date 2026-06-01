"""Cognee knowledge engine initialization and operations."""
import logging
import os
from typing import Any

import cognee
from cognee.infrastructure.databases.graph import get_graph_engine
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

    # Configure LLM for Cognee — detect available API key
    llm_config = _resolve_cognee_llm()
    if llm_config:
        cognee.config.set_llm_config(llm_config)
        logger.info("Cognee LLM configured: %s", llm_config.get("llm_model"))
    else:
        logger.warning("No LLM API key found for Cognee — KG enrichment will fail")

    # Skip Cognee's 30s connection test — litellm handles routing internally
    os.environ["COGNEE_SKIP_CONNECTION_TEST"] = "true"

    logger.info("Cognee initialized with FalkorDB graph + LanceDB vector stores")


def _resolve_cognee_llm() -> dict | None:
    """Resolve Cognee LLM config from the app's configured fast_model.

    Derives the provider and API key from the litellm model string
    (e.g. "minimax/MiniMax-M2.7-highspeed" → provider=minimax, key=MINIMAX_API_KEY).
    """
    model = settings.fast_model  # e.g. "minimax/MiniMax-M2.7-highspeed"

    # Map litellm provider prefixes to env var names
    key_map = {
        "minimax": "MINIMAX_API_KEY",
        "gemini": "GEMINI_API_KEY",
        "openai": "OPENAI_API_KEY",
        "anthropic": "ANTHROPIC_API_KEY",
    }

    # Extract provider from model string (part before '/')
    provider = model.split("/")[0] if "/" in model else "openai"
    env_var = key_map.get(provider)
    api_key = os.environ.get(env_var, "") if env_var else ""

    if not api_key:
        # Fallback: try any available key
        for prov, var in key_map.items():
            key = os.environ.get(var, "")
            if key:
                provider = prov
                api_key = key
                break

    if not api_key:
        return None

    return {
        "llm_provider": "litellm",
        "llm_model": model,
        "llm_api_key": api_key,
    }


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
    # cognee 0.5.x renamed the scoping arg from `dataset_name` to `datasets`
    # (accepts a single name or a list). Passing `dataset_name` silently fell into
    # **kwargs and cognified ALL datasets — a cross-tenant scope bug (Veracity-c9be).
    await cognee.cognify(datasets=namespaced_dataset)
    logger.info(f"Cognified dataset: {namespaced_dataset}")


async def search_knowledge(query: str, user_id: str, dataset_name: str) -> list:
    """Search the knowledge graph using Cognee's hybrid search.

    Args:
        query: The search query
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to search in
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    # cognee 0.5.x: scoping arg is `datasets` (single name or list); `dataset_name`
    # is no longer accepted by search() and would raise TypeError (Veracity-c9be).
    results = await cognee.search(query, datasets=namespaced_dataset)
    logger.info(f"Search completed for query: {query}, found {len(results)} results")
    return results


async def reset_dataset(user_id: str, dataset_name: str) -> None:
    """Reset a dataset (useful for testing).

    Args:
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to reset
    """
    # cognee 0.5.x: `cognee.delete` now deletes a single data item by UUID, not a
    # whole dataset by name. Delete the namespaced dataset(s) via the datasets API
    # instead. Idempotent — no-op if the dataset was never created (Veracity-c9be).
    from cognee.modules.data.methods import delete_dataset, get_datasets_by_name
    from cognee.modules.users.methods import get_default_user

    namespaced_dataset = _get_dataset_name(user_id, dataset_name)
    user = await get_default_user()
    datasets = await get_datasets_by_name(namespaced_dataset, user.id)
    for dataset in datasets:
        await delete_dataset(dataset)
    logger.info(f"Reset dataset: {namespaced_dataset}")


async def get_extracted_graph(
    user_id: str, dataset_name: str
) -> list[dict[str, Any]]:
    """Retrieve entities and relationships extracted by cognify from FalkorDB.

    Queries the Cognee graph engine for all edges (triplets) and returns
    them as structured records with subject, predicate, and object details.

    Args:
        user_id: The user ID for multi-tenant data isolation
        dataset_name: The dataset name to retrieve graph data for

    Returns:
        A list of triplet dicts, each containing:
            subject, subject_type, predicate, object, object_type, confidence
        Returns an empty list if FalkorDB is empty or unreachable.
    """
    namespaced_dataset = _get_dataset_name(user_id, dataset_name)

    try:
        graph_engine = await get_graph_engine()

        if await graph_engine.is_empty():
            logger.info(f"Graph is empty for dataset: {namespaced_dataset}")
            return []

        # get_graph_data() returns (nodes, edges) from the graph store.
        # Nodes are dicts with at minimum an 'id' key; edges link source→target.
        graph_data = await graph_engine.get_graph_data()

        # graph_data is typically a tuple (nodes_list, edges_list)
        if not graph_data or len(graph_data) < 2:
            logger.info(f"No graph data returned for dataset: {namespaced_dataset}")
            return []

        raw_nodes, raw_edges = graph_data[0], graph_data[1]

        # Build a lookup from node id → node properties for enrichment
        node_map: dict[str, dict[str, Any]] = {}
        for node in raw_nodes:
            if isinstance(node, dict):
                node_id = str(node.get("id", node.get("uuid", "")))
                node_map[node_id] = node
            elif isinstance(node, (list, tuple)) and len(node) >= 2:
                # (id, properties_dict) format
                node_id = str(node[0])
                props = node[1] if isinstance(node[1], dict) else {}
                node_map[node_id] = {"id": node_id, **props}

        triplets: list[dict[str, Any]] = []

        for edge in raw_edges:
            try:
                if isinstance(edge, dict):
                    source_id = str(edge.get("source_node_id", edge.get("source", "")))
                    target_id = str(edge.get("target_node_id", edge.get("target", "")))
                    relationship = str(
                        edge.get("relationship_name", edge.get("relationship_type", "related"))
                    )
                    edge_props = edge
                elif isinstance(edge, (list, tuple)) and len(edge) >= 3:
                    # (source_id, target_id, relationship, properties) format
                    source_id = str(edge[0])
                    target_id = str(edge[1])
                    relationship = str(edge[2]) if len(edge) > 2 else "related"
                    edge_props = edge[3] if len(edge) > 3 and isinstance(edge[3], dict) else {}
                else:
                    continue

                source_node = node_map.get(source_id, {})
                target_node = node_map.get(target_id, {})

                triplets.append({
                    "subject": source_node.get("name", source_node.get("label", source_id)),
                    "subject_type": source_node.get(
                        "type", source_node.get("node_type", "entity")
                    ),
                    "predicate": relationship,
                    "object": target_node.get("name", target_node.get("label", target_id)),
                    "object_type": target_node.get(
                        "type", target_node.get("node_type", "entity")
                    ),
                    "confidence": float(
                        edge_props.get("confidence", edge_props.get("weight", 1.0))
                        if isinstance(edge_props, dict)
                        else 1.0
                    ),
                })
            except (KeyError, ValueError, TypeError) as e:
                logger.debug(f"Skipping malformed edge: {e}")
                continue

        logger.info(
            f"Retrieved {len(triplets)} triplets from dataset: {namespaced_dataset}"
        )
        return triplets

    except ConnectionError:
        logger.warning("FalkorDB unreachable — returning empty graph")
        return []
    except Exception as e:
        logger.error(f"Failed to retrieve graph data: {e}")
        return []
