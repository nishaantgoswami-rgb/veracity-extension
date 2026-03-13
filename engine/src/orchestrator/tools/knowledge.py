"""Cognee knowledge store tools (add + search)."""
from pydantic import BaseModel, Field

from .base import BaseTool


class AddToKnowledgeInput(BaseModel):
    content: str = Field(description="Text content to add to the knowledge graph")
    source_url: str = Field(default="", description="Source URL for provenance")
    dataset: str = Field(default="default", description="Dataset name for scoping")
    user_id: str = Field(description="User ID for multi-tenant data isolation")


class AddToKnowledgeOutput(BaseModel):
    success: bool
    message: str


class AddToKnowledgeTool(BaseTool):
    name = "add_to_knowledge"
    description = (
        "Add content to the knowledge graph via Cognee. The content will be "
        "automatically processed to extract entities and relationships. "
        "Use after scraping articles to build the knowledge base."
    )

    async def execute(self, input: AddToKnowledgeInput) -> AddToKnowledgeOutput:
        from ...knowledge.engine import add_content, cognify

        try:
            await add_content(
                input.content,
                user_id=input.user_id,
                dataset_name=input.dataset,
            )
            await cognify(user_id=input.user_id, dataset_name=input.dataset)
            return AddToKnowledgeOutput(
                success=True,
                message=f"Content added and cognified in dataset '{input.dataset}'",
            )
        except Exception as e:
            return AddToKnowledgeOutput(success=False, message=str(e))

    def input_schema(self) -> dict:
        return AddToKnowledgeInput.model_json_schema()


class SearchKnowledgeInput(BaseModel):
    query: str = Field(description="Search query for the knowledge graph")
    dataset: str = Field(default="default", description="Dataset to search in")
    user_id: str = Field(description="User ID for multi-tenant data isolation")


class SearchKnowledgeOutput(BaseModel):
    results: list[dict]  # Cognee search results (structure varies)
    query: str


class SearchKnowledgeTool(BaseTool):
    name = "search_knowledge"
    description = (
        "Search the knowledge graph using hybrid graph+vector search. "
        "Returns relevant entities, relationships, and text chunks. "
        "Use to find connections and cross-reference information."
    )

    async def execute(self, input: SearchKnowledgeInput) -> SearchKnowledgeOutput:
        from ...knowledge.engine import search_knowledge

        results = await search_knowledge(
            input.query,
            user_id=input.user_id,
            dataset_name=input.dataset,
        )
        # Convert Cognee results to dicts for serialization
        serialized = [
            r.model_dump() if hasattr(r, "model_dump") else dict(r)
            for r in results
        ]
        return SearchKnowledgeOutput(results=serialized, query=input.query)

    def input_schema(self) -> dict:
        return SearchKnowledgeInput.model_json_schema()
