from cognee.infrastructure.engine import DataPoint
from pydantic import Field


class NarrativeFrame(DataPoint):
    """A narrative frame used to present information.

    Narrative frames represent different perspectives or framings of the same story.
    For example, a story about an economic policy might have different frames:
    - "Conservative framing" - emphasizing different aspects
    - "Economic focus" - highlighting financial implications
    - "Labor perspective" - worker-focused analysis

    The system detects these frames to help users understand how different
    sources present the same information from different angles.
    """

    label: str = ""  # e.g., "Conservative framing", "Economic focus"
    emphasis: list[str] = Field(default_factory=list)  # what this frame highlights
    omissions: list[str] = Field(default_factory=list)  # what this frame leaves out
    source_refs: list[str] = Field(default_factory=list)
    user_id: str = ""

    metadata: dict = {"index_fields": ["label"]}
