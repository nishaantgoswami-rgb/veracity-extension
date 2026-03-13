from cognee.infrastructure.engine import DataPoint
from pydantic import Field


class TimelineEvent(DataPoint):
    """An event in a timeline during investigation.

    Timeline events capture chronologically ordered information from sources.
    The system tracks conflicting dates from different sources to show
    the user where evidence is consistent or contested.

    Dates are stored as ISO 8601 strings or date ranges to accommodate
    sources that report different levels of temporal precision.
    """

    date: str = ""  # ISO 8601 date or date range
    description: str = ""
    source_refs: list[str] = Field(default_factory=list)
    confidence: float = Field(default=0.5, ge=0.0, le=1.0)
    conflicting_dates: list[str] = Field(
        default_factory=list
    )  # alternative dates from other sources
    user_id: str = ""

    metadata: dict = {"index_fields": ["description"]}
