# Source Hunter Agent: Multi-Pass SearXNG Search with Query Variations

## Bead: Veracity-2ou.1

## Goal
Build the Source Hunter agent that generates query variations from the original query, runs parallel SearXNG searches, deduplicates results, classifies sources by domain type, and scores credibility structurally (not judgmentally). The agent is called by the orchestrator's `search_web` tool but adds multi-pass intelligence on top.

## Files to Create
- `engine/src/agents/__init__.py` — update with agent exports
- `engine/src/agents/source_hunter.py` — the Source Hunter agent

## Requirements

### 1. Query Variation Generation

The agent takes the user's query and generates variations to broaden search coverage:

```python
"""Source Hunter: multi-pass search with query variations."""
import asyncio
from pydantic import BaseModel, Field
from ..orchestrator.tools.search_web import SearchWebTool, SearchWebInput, SearchResult
from ..config import settings


class SourceClassification(BaseModel):
    """Classification of a source based on URL/domain patterns."""
    domain: str
    source_type: str  # government, academic, news, blog, social_media, legal, data_repository, other
    is_primary: bool  # likely a primary/original source
    credibility_indicators: dict = Field(default_factory=dict)


class HunterResult(BaseModel):
    """A source found by the hunter with classification."""
    url: str
    title: str
    snippet: str
    classification: SourceClassification
    found_by_queries: list[str] = Field(default_factory=list)  # which query variations found this


class SourceHunterOutput(BaseModel):
    """Output of a Source Hunter run."""
    sources: list[HunterResult]
    queries_used: list[str]
    total_raw_results: int
    deduplicated_count: int


class SourceHunter:
    """Multi-pass search agent that finds and classifies sources."""

    def __init__(self, searxng_url: str = "http://searxng:8080"):
        self.search_tool = SearchWebTool(searxng_url=searxng_url)

    async def hunt(
        self,
        query: str,
        max_variations: int = 5,
        max_results_per_query: int = 10,
    ) -> SourceHunterOutput:
        """Run multi-pass search with query variations."""
        # Generate variations
        variations = self._generate_variations(query, max_variations)

        # Run all searches in parallel
        tasks = [
            self.search_tool.execute(
                SearchWebInput(query=v, max_results=max_results_per_query)
            )
            for v in variations
        ]
        results = await asyncio.gather(*tasks, return_exceptions=True)

        # Collect and deduplicate
        seen_urls: dict[str, HunterResult] = {}
        total_raw = 0

        for variation, result in zip(variations, results):
            if isinstance(result, Exception):
                continue
            total_raw += len(result.results)
            for sr in result.results:
                if sr.url in seen_urls:
                    seen_urls[sr.url].found_by_queries.append(variation)
                else:
                    classification = self._classify_source(sr.url)
                    seen_urls[sr.url] = HunterResult(
                        url=sr.url,
                        title=sr.title,
                        snippet=sr.snippet,
                        classification=classification,
                        found_by_queries=[variation],
                    )

        # Sort: primary sources first, then by how many queries found them
        sources = sorted(
            seen_urls.values(),
            key=lambda s: (
                -int(s.classification.is_primary),
                -len(s.found_by_queries),
            ),
        )

        return SourceHunterOutput(
            sources=sources,
            queries_used=variations,
            total_raw_results=total_raw,
            deduplicated_count=len(sources),
        )

    def _generate_variations(self, query: str, max_count: int) -> list[str]:
        """Generate search query variations.

        Strategies:
        1. Original query (always included)
        2. Quoted exact phrase
        3. Key terms only (remove stop words)
        4. Add "site:.gov OR site:.edu" for primary sources
        5. Add "original document" or "press release" for primary sources
        """
        variations = [query]

        # Quoted phrase
        if " " in query and len(query) < 100:
            variations.append(f'"{query}"')

        # Primary source variation
        variations.append(f"{query} site:.gov OR site:.edu OR site:.org")

        # Document-focused
        variations.append(f"{query} original document OR report OR study")

        # News variation
        variations.append(f"{query} news analysis")

        return variations[:max_count]

    def _classify_source(self, url: str) -> SourceClassification:
        """Classify a source based on URL domain patterns.

        This is structural classification only — no judgment of trustworthiness.
        """
        url_lower = url.lower()
        domain = url_lower.split("/")[2] if len(url_lower.split("/")) > 2 else url_lower

        source_type = "other"
        is_primary = False
        indicators: dict = {}

        if ".gov" in domain:
            source_type = "government"
            is_primary = True
            indicators["domain_authority"] = "government"
        elif ".edu" in domain:
            source_type = "academic"
            is_primary = True
            indicators["domain_authority"] = "academic"
        elif any(x in domain for x in ["arxiv.org", "pubmed", "ncbi.nlm.nih.gov", "doi.org"]):
            source_type = "academic"
            is_primary = True
            indicators["domain_authority"] = "research_repository"
        elif any(x in domain for x in ["reuters.com", "apnews.com", "bbc.com", "bbc.co.uk"]):
            source_type = "news"
            indicators["wire_service"] = True
        elif any(x in domain for x in ["nytimes.com", "washingtonpost.com", "theguardian.com", "wsj.com"]):
            source_type = "news"
            indicators["major_outlet"] = True
        elif any(x in domain for x in ["substack.com", "medium.com", "blog"]):
            source_type = "blog"
        elif any(x in domain for x in ["twitter.com", "x.com", "facebook.com", "reddit.com"]):
            source_type = "social_media"
        elif any(x in domain for x in ["courtlistener.com", "law.cornell.edu", "pacer"]):
            source_type = "legal"
            is_primary = True
        elif any(x in domain for x in ["github.com", "data.", "datasets"]):
            source_type = "data_repository"
            is_primary = True
        elif ".pdf" in url_lower:
            indicators["document_format"] = "pdf"
            is_primary = True  # PDFs are often primary documents

        indicators["has_https"] = url_lower.startswith("https")

        return SourceClassification(
            domain=domain,
            source_type=source_type,
            is_primary=is_primary,
            credibility_indicators=indicators,
        )
```

## Acceptance Criteria
- [ ] `SourceHunter` class with `hunt()` method that takes a query and returns `SourceHunterOutput`
- [ ] Query variations include: original, quoted, primary-source-focused, document-focused, news
- [ ] Parallel SearXNG searches via `asyncio.gather()`
- [ ] URL-based deduplication with tracking of which queries found each source
- [ ] Source classification by domain pattern (government, academic, news, blog, social_media, legal, data_repository, other)
- [ ] `is_primary` flag set for government, academic, legal, and data sources
- [ ] Results sorted: primary sources first, then by cross-query frequency
- [ ] No credibility *judgments* — only structural indicators (domain type, format, protocol)
- [ ] `ruff check engine/src/agents/source_hunter.py` passes

## Reference
See `docs/0014-investigation-engine-cognee.md` section 4 (Phase 2) for the search strategy.
See `crates/service/src/research/mod.rs` function `calculate_provenance()` for the existing URL-based classification pattern to port.
