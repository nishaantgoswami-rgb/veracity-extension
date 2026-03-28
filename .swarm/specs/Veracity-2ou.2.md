# Content Extractor Agent: Scrape Articles, Cognify, Extract Claims

## Bead: Veracity-2ou.2

## Goal
Build the Content Extractor agent that takes URLs from the Source Hunter, scrapes full article text, feeds content to Cognee via add()+cognify() for entity/relationship extraction, and runs LLM-powered claim extraction. Creates Source and Claim DataPoints in the knowledge graph.

## Files to Create
- `engine/src/agents/content_extractor.py` — the Content Extractor agent

## Files to Modify
- `engine/pyproject.toml` — add `trafilatura` for article extraction
- `engine/src/agents/__init__.py` — export ContentExtractor

## Requirements

### 1. Add trafilatura Dependency

In `engine/pyproject.toml`:
```toml
dependencies = [
    # ... existing ...
    "trafilatura>=1.12.0",  # article text extraction from HTML
]
```

### 2. Content Extractor Agent (`engine/src/agents/content_extractor.py`)

```python
"""Content Extractor: scrapes articles, cognifies, extracts claims."""
import asyncio
import json
from typing import AsyncGenerator

import httpx
import litellm
import trafilatura

from pydantic import BaseModel, Field

from ..config import settings
from ..knowledge.engine import add_content, cognify
from ..models import Claim, Source, ClaimStatus, SourceType
from .source_hunter import HunterResult


class ExtractionResult(BaseModel):
    """Result of extracting content from a single source."""
    url: str
    title: str
    text: str
    claims: list[dict] = Field(default_factory=list)
    success: bool = True
    error: str | None = None


class ContentExtractorOutput(BaseModel):
    """Output of the Content Extractor for all sources."""
    extracted: list[ExtractionResult]
    total_claims: int
    sources_scraped: int
    sources_failed: int


class ContentExtractor:
    """Agent that scrapes articles, cognifies content, and extracts claims."""

    def __init__(self, max_concurrent: int = 5):
        self.max_concurrent = max_concurrent
        self.model = settings.llm_model

    async def extract_all(
        self,
        sources: list[HunterResult],
        dataset_name: str = "default",
    ) -> AsyncGenerator[ExtractionResult, None]:
        """Extract content from all sources, yielding results as they complete.

        This is an async generator so the orchestrator can stream progress.
        """
        semaphore = asyncio.Semaphore(self.max_concurrent)

        async def _extract_one(source: HunterResult) -> ExtractionResult:
            async with semaphore:
                return await self._extract_source(source, dataset_name)

        tasks = [asyncio.create_task(_extract_one(s)) for s in sources]

        for task in asyncio.as_completed(tasks):
            result = await task
            yield result

    async def extract_batch(
        self,
        sources: list[HunterResult],
        dataset_name: str = "default",
    ) -> ContentExtractorOutput:
        """Extract content from all sources, return batch result."""
        results: list[ExtractionResult] = []
        async for result in self.extract_all(sources, dataset_name):
            results.append(result)

        total_claims = sum(len(r.claims) for r in results)
        sources_ok = sum(1 for r in results if r.success)
        sources_failed = sum(1 for r in results if not r.success)

        return ContentExtractorOutput(
            extracted=results,
            total_claims=total_claims,
            sources_scraped=sources_ok,
            sources_failed=sources_failed,
        )

    async def _extract_source(
        self, source: HunterResult, dataset_name: str
    ) -> ExtractionResult:
        """Extract content from a single source."""
        try:
            # Step 1: Scrape the article
            text, title = await self._scrape(source.url)
            if not text:
                return ExtractionResult(
                    url=source.url,
                    title=source.title,
                    text="",
                    success=False,
                    error="Failed to extract article text",
                )

            # Step 2: Add to Cognee knowledge graph
            await add_content(
                f"Source: {source.url}\nTitle: {title}\n\n{text}",
                dataset_name=dataset_name,
            )
            await cognify(dataset_name=dataset_name)

            # Step 3: Extract claims via LLM
            claims = await self._extract_claims(text, source.url)

            return ExtractionResult(
                url=source.url,
                title=title or source.title,
                text=text[:5000],  # truncate for the result object
                claims=claims,
                success=True,
            )
        except Exception as e:
            return ExtractionResult(
                url=source.url,
                title=source.title,
                text="",
                success=False,
                error=str(e),
            )

    async def _scrape(self, url: str) -> tuple[str, str]:
        """Scrape article text using trafilatura.

        Returns (text, title) tuple.
        """
        async with httpx.AsyncClient(
            follow_redirects=True,
            timeout=30.0,
            headers={"User-Agent": "Veracity/1.0 (research engine)"},
        ) as client:
            resp = await client.get(url)
            resp.raise_for_status()
            html = resp.text

        # Use trafilatura for high-quality text extraction
        result = trafilatura.extract(
            html,
            include_comments=False,
            include_tables=True,
            favor_recall=True,
            url=url,
        )

        # Extract title
        metadata = trafilatura.extract_metadata(html, url=url)
        title = ""
        if metadata:
            title = metadata.title or ""

        return result or "", title

    async def _extract_claims(self, text: str, source_url: str) -> list[dict]:
        """Extract factual claims from article text using LLM.

        Returns list of claim dicts with: text, attribution, is_opinion, confidence.
        """
        # Truncate text for LLM context
        truncated = text[:8000] if len(text) > 8000 else text

        prompt = f"""Extract all factual claims and assertions from the following article text.

For each claim, provide:
- "text": the claim statement (concise, one sentence)
- "attribution": who made the claim (person, organization, or "author" if the article itself asserts it)
- "is_opinion": true if this is an opinion/editorial judgment, false if it's a factual assertion
- "confidence": 0.0-1.0 how confident you are in the extraction accuracy

Return a JSON array of claims. Extract at least 3 claims if possible.

Article text:
{truncated}

Return ONLY the JSON array, no other text."""

        try:
            response = await litellm.acompletion(
                model=self.model,
                messages=[
                    {"role": "system", "content": "You extract factual claims from text. Return only valid JSON."},
                    {"role": "user", "content": prompt},
                ],
                api_key=settings.llm_api_key,
                temperature=0.1,  # low temperature for extraction accuracy
            )

            content = response.choices[0].message.content or "[]"
            # Strip markdown code fences if present
            content = content.strip()
            if content.startswith("```"):
                content = content.split("\n", 1)[1] if "\n" in content else content[3:]
            if content.endswith("```"):
                content = content[:-3]
            content = content.strip()

            claims = json.loads(content)
            if not isinstance(claims, list):
                claims = []

            return claims
        except Exception:
            return []
```

### 3. Update Agents Init

```python
# engine/src/agents/__init__.py
from .source_hunter import SourceHunter, SourceHunterOutput, HunterResult
from .content_extractor import ContentExtractor, ContentExtractorOutput, ExtractionResult

__all__ = [
    "SourceHunter", "SourceHunterOutput", "HunterResult",
    "ContentExtractor", "ContentExtractorOutput", "ExtractionResult",
]
```

## Acceptance Criteria
- [ ] `trafilatura` added to `pyproject.toml` dependencies
- [ ] `ContentExtractor` class with `extract_all()` (async generator) and `extract_batch()` methods
- [ ] Article scraping uses trafilatura for high-quality text extraction
- [ ] Scraped content fed to Cognee via `add_content()` + `cognify()`
- [ ] LLM-powered claim extraction produces structured claims (text, attribution, is_opinion, confidence)
- [ ] Concurrent scraping with semaphore (max 5 concurrent requests)
- [ ] Graceful error handling: failed scrapes return `success=False` with error message
- [ ] `extract_all()` yields results as they complete (not waiting for all)
- [ ] Text truncated appropriately for LLM context limits
- [ ] `ruff check engine/src/agents/content_extractor.py` passes

## Reference
See `docs/0014-investigation-engine-cognee.md` section 4 (Phase 2-3) for the extraction pipeline.
See `crates/service/src/research/mod.rs` for the existing article text approach.
