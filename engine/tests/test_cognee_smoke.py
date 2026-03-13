"""Smoke test: verify Cognee add/cognify/search works end-to-end."""
import pytest

from src.knowledge.engine import add_content, cognify, reset_dataset, search_knowledge


@pytest.mark.asyncio
async def test_cognee_pipeline():
    """Add content, cognify, then search should return relevant results."""
    test_user = "test_user"
    test_dataset = "test_smoke"

    # Clean slate
    await reset_dataset(test_user, test_dataset)

    # Add test content
    await add_content(
        "The United States Congress passed the Infrastructure Investment and Jobs Act "
        "in November 2021. President Biden signed it into law on November 15, 2021. "
        "The law allocated $1.2 trillion for infrastructure projects.",
        user_id=test_user,
        dataset_name=test_dataset,
    )

    # Cognify (extract entities and relationships)
    await cognify(user_id=test_user, dataset_name=test_dataset)

    # Search should find relevant results
    results = await search_knowledge(
        "infrastructure spending legislation",
        user_id=test_user,
        dataset_name=test_dataset,
    )

    assert len(results) > 0, "Search should return at least one result"

    # Cleanup
    await reset_dataset(test_user, test_dataset)
