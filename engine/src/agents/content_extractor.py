"""Content Extractor: scrapes articles, cognifies, extracts claims."""
import asyncio
import json
from collections.abc import AsyncGenerator

import httpx
import trafilatura
from pydantic import BaseModel, Field

from ..config import settings
from ..knowledge.engine import add_content, cognify
from ..llm_client import acomplete
from ..ssrf import safe_get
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
        user_id: str = "default",
    ) -> AsyncGenerator[ExtractionResult, None]:
        """Extract content from all sources, yielding results as they complete.

        This is an async generator so the orchestrator can stream progress.
        """
        semaphore = asyncio.Semaphore(self.max_concurrent)

        async def _extract_one(source: HunterResult) -> ExtractionResult:
            async with semaphore:
                return await self._extract_source(source, dataset_name, user_id)

        tasks = [asyncio.create_task(_extract_one(s)) for s in sources]

        for task in asyncio.as_completed(tasks):
            result = await task
            yield result

    async def extract_batch(
        self,
        sources: list[HunterResult],
        dataset_name: str = "default",
        user_id: str = "default",
    ) -> ContentExtractorOutput:
        """Extract content from all sources, return batch result."""
        results: list[ExtractionResult] = []
        async for result in self.extract_all(sources, dataset_name, user_id):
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
        self, source: HunterResult, dataset_name: str, user_id: str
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
                user_id=user_id,
                dataset_name=dataset_name,
            )
            await cognify(user_id=user_id, dataset_name=dataset_name)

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
            follow_redirects=False,
            timeout=30.0,
            headers={"User-Agent": "Veracity/1.0 (research engine)"},
        ) as client:
            # SSRF guard: validate scheme + resolved IP, re-validating redirects. (C4)
            resp = await safe_get(client, url)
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
- "attribution": who made the claim (person, organization, or "author"
  if the article itself asserts it)
- "is_opinion": true if this is an opinion/editorial judgment, false if it's a factual assertion
- "confidence": 0.0-1.0 how confident you are in the extraction accuracy

Return a JSON array of claims. Extract at least 3 claims if possible.

Article text:
{truncated}

Return ONLY the JSON array, no other text."""

        try:
            response = await acomplete(
                model=self.model,
                messages=[
                    {
                        "role": "system",
                        "content": "You extract factual claims from text. Return only valid JSON.",
                    },
                    {"role": "user", "content": prompt},
                ],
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
