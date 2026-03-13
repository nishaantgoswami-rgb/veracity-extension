"""Abstract base class for orchestrator tools."""
from abc import ABC, abstractmethod
from typing import Any, TypeVar

from pydantic import BaseModel

InputT = TypeVar("InputT", bound=BaseModel)
OutputT = TypeVar("OutputT", bound=BaseModel)


class BaseTool(ABC):
    """Abstract tool that the orchestrator can dispatch."""

    name: str  # unique tool name for registry lookup
    description: str  # natural language description for LLM

    @abstractmethod
    async def execute(self, input: BaseModel) -> BaseModel:
        """Execute the tool with typed input, return typed output."""
        ...

    def to_openai_function(self) -> dict:
        """Convert to OpenAI function-calling schema for LLM tool use."""
        return {
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
                "parameters": self.input_schema(),
            },
        }

    @abstractmethod
    def input_schema(self) -> dict:
        """Return JSON Schema for the tool's input model."""
        ...
