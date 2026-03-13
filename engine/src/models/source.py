from cognee.infrastructure.engine import DataPoint
from pydantic import Field

from .enums import SourceType


class Source(DataPoint):
    """A source document in the investigation domain.

    Sources are the foundational elements of investigation - articles, documents,
    social media posts, etc. that provide evidence for claims.

    The credibility_indicators field contains structural indicators, NOT judgments:
    - has_byline: bool - whether the source has a named author
    - has_date: bool - whether the source has a publication date
    - domain_type: str - type derived from URL patterns
    - citation_count: int - how many other sources cite this
    - is_primary: bool - whether this is a primary source

    These are structural facts that help users evaluate evidence, not
    credibility assessments made by the system.
    """

    url: str = ""
    title: str = ""
    full_text: str = ""
    source_type: SourceType = SourceType.OTHER
    credibility_indicators: dict = Field(default_factory=dict)
    # Structural indicators, NOT judgments:
    # - has_byline: bool
    # - has_date: bool
    # - domain_type: str (from URL patterns)
    # - citation_count: int (how many other sources cite this)
    # - is_primary: bool
    published_date: str | None = None
    author: str | None = None
    user_id: str = ""

    metadata: dict = {"index_fields": ["title", "full_text"]}
