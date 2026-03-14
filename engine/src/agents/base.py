"""Base agent class for investigation agents."""
import logging

import litellm

from ..config import settings
from ..orchestrator.event_bus import EventBus, get_event_bus

logger = logging.getLogger(__name__)


class BaseAgent:
    """Base class for all investigation agents.

    Provides common functionality like LLM calling and event emission.
    """

    def __init__(
        self,
        model: str | None = None,
        event_bus: EventBus | None = None,
    ):
        """Initialize the agent.

        Args:
            model: LLM model to use. Defaults to settings.llm_model.
            event_bus: Event bus for emitting events. Defaults to global instance.
        """
        self.model = model or settings.llm_model
        self.event_bus = event_bus or get_event_bus()

    async def _call_llm(
        self,
        system_prompt: str,
        user_content: str,
        response_format: dict | None = None,
    ) -> str:
        """Call the LLM with a prompt.

        Args:
            system_prompt: System prompt to use.
            user_content: User content/message.
            response_format: Optional response format (e.g., {"type": "json_object"}).

        Returns:
            The LLM response content as a string.
        """
        messages = [
            {"role": "system", "content": system_prompt},
            {"role": "user", "content": user_content},
        ]

        try:
            response = await litellm.acompletion(
                model=self.model,
                messages=messages,
                response_format=response_format,
                max_tokens=8192,
            )
            content = response.choices[0].message.content
            if content is None:
                return ""
            return content
        except Exception as e:
            logger.error("LLM call failed: %s", e)
            raise
