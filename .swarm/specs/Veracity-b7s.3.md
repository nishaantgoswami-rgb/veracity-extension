# Timeline Builder Agent: Extract Temporal Events, Order Chronologically

## Bead: Veracity-b7s.3

## Goal
Build the Timeline Builder agent that extracts date-anchored events from sources, orders them chronologically, and flags conflicts where sources disagree on timing. Detects coordinated publication timing and anachronistic evidence patterns.

## Files to Create
- `engine/src/agents/timeline_builder.py` — the Timeline Builder agent

## Files to Modify
- `engine/src/agents/__init__.py` — export TimelineBuilder

## Requirements

### 1. Timeline Builder Agent (`engine/src/agents/timeline_builder.py`)

```python
"""Timeline Builder: extracts and orders temporal events from sources."""
import json
from datetime import datetime, date

import litellm

from pydantic import BaseModel, Field

from ..config import settings
from ..knowledge.engine import search_knowledge


class TimelineEventResult(BaseModel):
    """A single event on the timeline."""
    date: str  # ISO 8601 date or "YYYY-MM" or "YYYY" for imprecise dates
    date_precision: str = "day"  # "day", "month", "year", "approximate"
    description: str
    source_urls: list[str] = Field(default_factory=list)
    conflicting_dates: list[dict] = Field(default_factory=list)
    # Each conflict: {"date": "...", "source_url": "...", "note": "..."}
    confidence: float = Field(ge=0.0, le=1.0, default=0.5)


class TimelineConflict(BaseModel):
    """A conflict where sources disagree on timing."""
    event_description: str
    dates_reported: list[dict]  # [{"date": "...", "source_url": "...", "source_title": "..."}]
    note: str = ""


class PublicationCluster(BaseModel):
    """A cluster of sources published around the same time (coordinated publication detection)."""
    date: str
    source_urls: list[str]
    window_hours: int  # how close the publications are
    note: str = ""


class TimelineBuilderOutput(BaseModel):
    """Output of the Timeline Builder."""
    events: list[TimelineEventResult]
    conflicts: list[TimelineConflict]
    publication_clusters: list[PublicationCluster]
    date_range: dict = Field(default_factory=dict)  # {"earliest": "...", "latest": "..."}
    total_events: int = 0


class TimelineBuilder:
    """Agent that extracts temporal events and builds a chronological timeline.

    Detects:
    - Date-anchored events from source text
    - Conflicts where sources report different dates for the same event
    - Coordinated publication timing (many sources published close together)
    - Anachronistic evidence (evidence that predates the event it describes)
    """

    def __init__(self):
        self.model = settings.llm_model

    async def build_timeline(
        self,
        sources: list[dict],
        query: str,
        dataset_name: str = "default",
    ) -> TimelineBuilderOutput:
        """Extract events from sources and build a timeline.

        Args:
            sources: List of source dicts with url, title, text, published_date
            query: Original investigation query for context
            dataset_name: Cognee dataset for additional context
        """
        if not sources:
            return TimelineBuilderOutput(
                events=[], conflicts=[], publication_clusters=[], total_events=0
            )

        # Extract events from sources via LLM
        events = await self._extract_events(sources, query)

        # Detect conflicts (same event, different dates)
        conflicts = self._detect_conflicts(events)

        # Detect publication timing clusters
        clusters = self._detect_publication_clusters(sources)

        # Sort events chronologically
        events.sort(key=lambda e: e.date)

        # Calculate date range
        date_range = {}
        if events:
            date_range = {
                "earliest": events[0].date,
                "latest": events[-1].date,
            }

        return TimelineBuilderOutput(
            events=events,
            conflicts=conflicts,
            publication_clusters=clusters,
            date_range=date_range,
            total_events=len(events),
        )

    async def _extract_events(
        self, sources: list[dict], query: str
    ) -> list[TimelineEventResult]:
        """Extract date-anchored events from source texts."""
        source_texts = []
        for i, s in enumerate(sources[:12]):
            text = s.get("text", "")[:2000]
            source_texts.append(
                f"[Source {i+1}] {s.get('title', 'Unknown')}\n"
                f"URL: {s.get('url', '')}\n"
                f"Published: {s.get('published_date', 'unknown')}\n"
                f"Text:\n{text}\n---"
            )

        prompt = f"""Extract all date-anchored events from these sources about: "{query}"

{chr(10).join(source_texts)}

For each event, provide:
- "date": ISO 8601 date (YYYY-MM-DD). Use YYYY-MM if only month known, YYYY if only year.
- "date_precision": "day", "month", "year", or "approximate"
- "description": concise description of what happened
- "source_urls": which sources mention this event (use the URLs above)
- "confidence": 0.0-1.0 confidence in the date accuracy

If multiple sources report DIFFERENT dates for the same event, include all versions as separate entries and note the conflict.

Return a JSON array of events. Extract ALL date-anchored events, even minor ones.

Return ONLY the JSON array."""

        try:
            response = await litellm.acompletion(
                model=self.model,
                messages=[
                    {"role": "system", "content": (
                        "You extract date-anchored events from text for timeline construction. "
                        "Be precise about dates. When sources disagree on timing, include "
                        "all versions. Flag approximate or uncertain dates."
                    )},
                    {"role": "user", "content": prompt},
                ],
                api_key=settings.llm_api_key,
                temperature=0.1,
            )

            content = response.choices[0].message.content or "[]"
            content = content.strip()
            if content.startswith("```"):
                content = content.split("\n", 1)[1] if "\n" in content else content[3:]
            if content.endswith("```"):
                content = content[:-3]
            content = content.strip()

            events_data = json.loads(content)
            if not isinstance(events_data, list):
                events_data = []

            return [
                TimelineEventResult(
                    date=e.get("date", ""),
                    date_precision=e.get("date_precision", "day"),
                    description=e.get("description", ""),
                    source_urls=e.get("source_urls", []),
                    confidence=e.get("confidence", 0.5),
                )
                for e in events_data
                if e.get("date")
            ]

        except Exception:
            return []

    def _detect_conflicts(
        self, events: list[TimelineEventResult]
    ) -> list[TimelineConflict]:
        """Detect events where sources report different dates.

        Uses description similarity to find potential same-event conflicts.
        """
        # Simple approach: group events with similar descriptions
        # In production, this would use embedding similarity
        conflicts: list[TimelineConflict] = []
        used = set()

        for i, e1 in enumerate(events):
            if i in used:
                continue
            similar = [(e1.date, e1.source_urls)]

            for j, e2 in enumerate(events[i + 1:], start=i + 1):
                if j in used:
                    continue
                # Simple word overlap check
                words1 = set(e1.description.lower().split())
                words2 = set(e2.description.lower().split())
                overlap = len(words1 & words2) / max(len(words1 | words2), 1)

                if overlap > 0.5 and e1.date != e2.date:
                    similar.append((e2.date, e2.source_urls))
                    used.add(j)

            if len(similar) > 1:
                used.add(i)
                dates_reported = []
                for d, urls in similar:
                    for url in urls:
                        dates_reported.append({"date": d, "source_url": url})
                conflicts.append(TimelineConflict(
                    event_description=e1.description,
                    dates_reported=dates_reported,
                    note=f"Sources report {len(similar)} different dates for this event",
                ))

        return conflicts

    def _detect_publication_clusters(
        self, sources: list[dict]
    ) -> list[PublicationCluster]:
        """Detect clusters of sources published within a short window.

        Coordinated publication (many outlets publishing near-simultaneously)
        can indicate a press release, embargo lift, or coordinated campaign.
        """
        clusters: list[PublicationCluster] = []

        # Parse publication dates
        dated_sources = []
        for s in sources:
            pub_date = s.get("published_date")
            if not pub_date:
                continue
            try:
                dt = datetime.fromisoformat(pub_date.replace("Z", "+00:00"))
                dated_sources.append((dt, s.get("url", "")))
            except (ValueError, TypeError):
                continue

        if len(dated_sources) < 3:
            return clusters

        # Sort by date
        dated_sources.sort(key=lambda x: x[0])

        # Sliding window: find groups published within 24 hours
        window_hours = 24
        i = 0
        while i < len(dated_sources):
            cluster_urls = [dated_sources[i][1]]
            j = i + 1
            while j < len(dated_sources):
                diff = (dated_sources[j][0] - dated_sources[i][0]).total_seconds() / 3600
                if diff <= window_hours:
                    cluster_urls.append(dated_sources[j][1])
                    j += 1
                else:
                    break

            if len(cluster_urls) >= 3:
                clusters.append(PublicationCluster(
                    date=dated_sources[i][0].isoformat(),
                    source_urls=cluster_urls,
                    window_hours=window_hours,
                    note=f"{len(cluster_urls)} sources published within {window_hours}h window",
                ))
                i = j  # skip past the cluster
            else:
                i += 1

        return clusters
```

## Acceptance Criteria
- [ ] `TimelineBuilder` class with `build_timeline()` method
- [ ] Extracts date-anchored events from source texts via LLM
- [ ] Events sorted chronologically with date precision indicators
- [ ] Detects conflicts where sources report different dates for the same event
- [ ] Detects publication clusters (coordinated publication timing)
- [ ] Date range calculated (earliest to latest event)
- [ ] Handles imprecise dates (month-level, year-level, approximate)
- [ ] Returns empty result gracefully when no sources provided
- [ ] System prompt focused on precision and conflict detection
- [ ] `ruff check engine/src/agents/timeline_builder.py` passes

## Reference
See `docs/0014-investigation-engine-cognee.md` section 4 (Phase 4) — temporal patterns.
See ADR-0008 inference catalog: "coordinated publication, anachronistic evidence".
