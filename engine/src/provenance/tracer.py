"""Recursive provenance tracer that builds a DAG from a claim.

Performs breadth-first traversal of citation links, starting from a set of
source URLs and recursively following citation chains back toward primary
sources. The resulting ProvenanceDAG captures structural facts only — who
cited whom, at what depth, and how — with no credibility judgments.

Rate limited: max_fetches (default 20) total HTTP fetches per trace.
Depth limited: max_depth (default 4) hops from the original claim.
"""

import logging
import re
from collections import deque
import httpx

from ..models.enums import ConvergenceSignificance, EdgeRelationship
from ..ssrf import SsrfError, safe_get
from .citation_extractor import CitationExtractor
from .models import (
    CitationLink,
    ConvergencePoint,
    ProvenanceDAG,
    ProvenanceEdge,
    ProvenanceNode,
)

logger = logging.getLogger(__name__)

_USER_AGENT = (
    "Veracity/1.0 (provenance research tool; "
    "https://github.com/MCPL/Veracity)"
)

_FETCH_TIMEOUT = 10.0  # seconds per page fetch


class ProvenanceTracer:
    """Recursive provenance tracer that builds a DAG from a claim.

    Performs breadth-first traversal of citation links, building a
    ProvenanceDAG that shows how a claim traces back to primary sources.

    Rate limited: max_fetches (default 20) total HTTP fetches per trace.
    Depth limited: max_depth (default 4) hops from the original claim.
    """

    def __init__(self, max_depth: int = 4, max_fetches: int = 20) -> None:
        self.max_depth = max_depth
        self.max_fetches = max_fetches
        self._citation_extractor = CitationExtractor()

    # ── Public API ──

    async def trace(
        self,
        claim_id: str,
        claim_text: str,
        source_urls: list[str],
    ) -> ProvenanceDAG:
        """Trace a claim's provenance by following citation links breadth-first.

        Args:
            claim_id: Unique identifier for the claim being traced.
            claim_text: Human-readable claim text (used by LLM citation classifier).
            source_urls: Initial set of URLs that directly support the claim (depth 0).

        Returns:
            A ProvenanceDAG containing all discovered nodes and edges.
            Always returns a DAG even if all fetches fail (may be empty).
        """
        dag = ProvenanceDAG(claim_id=claim_id, claim_text=claim_text)

        # Shared HTTP client for connection reuse across all fetches.
        # Redirects are followed manually by safe_get so each hop is SSRF-validated. (C4)
        async with httpx.AsyncClient(
            follow_redirects=False,
            headers={"User-Agent": _USER_AGENT},
        ) as client:
            fetch_count = await self._trace_bfs(
                dag, claim_text, source_urls, client,
            )

        # Post-process: identify root nodes, convergence points, max depth
        self._finalize_dag(dag)

        logger.info(
            "Trace complete for claim %s: %d nodes, %d edges, %d fetches used",
            claim_id,
            len(dag.nodes),
            len(dag.edges),
            fetch_count,
        )
        return dag

    async def _trace_bfs(
        self,
        dag: ProvenanceDAG,
        claim_text: str,
        source_urls: list[str],
        client: httpx.AsyncClient,
    ) -> int:
        """Run the BFS traversal loop. Returns the number of fetches used."""
        # url → node_id for deduplication and edge creation
        visited: dict[str, str] = {}

        # Queue entries: (url, depth, parent_node_id | None, citation | None)
        queue: deque[tuple[str, int, str | None, CitationLink | None]] = deque()

        for url in source_urls:
            queue.append((url, 0, None, None))

        fetch_count = 0

        while queue:
            url, depth, parent_id, incoming_citation = queue.popleft()

            if depth > self.max_depth:
                logger.debug("Skipping %s — exceeds max_depth %d", url, self.max_depth)
                continue

            if url in visited:
                # URL already has a node — but we still need to record the edge
                if parent_id is not None and incoming_citation is not None:
                    existing_node_id = visited[url]
                    edge = self._make_edge(
                        source_id=parent_id,
                        target_id=existing_node_id,
                        citation=incoming_citation,
                    )
                    if not self._edge_exists(dag, edge):
                        dag.edges.append(edge)
                continue

            # Check fetch budget before fetching
            if fetch_count >= self.max_fetches:
                logger.debug("Fetch budget exhausted, skipping %s", url)
                # Still record incoming edge to a placeholder
                continue

            # Fetch the page
            fetch_count += 1
            logger.info(
                "Fetching [%d/%d] depth=%d %s",
                fetch_count,
                self.max_fetches,
                depth,
                url,
            )
            html = await self._fetch_page(url, client)

            # Build the node
            node_id = ProvenanceNode.make_id(url)
            visited[url] = node_id

            classification = self._classify_source(url)

            if html is not None:
                title = self._extract_title(html, url)
                excerpt = self._extract_excerpt(html, claim_text)
                citation_links = await self._citation_extractor.extract_citations(
                    html=html,
                    page_url=url,
                    claim_context=claim_text,
                )
            else:
                title = "(failed to fetch)"
                excerpt = ""
                citation_links = []

            node = ProvenanceNode(
                id=node_id,
                url=url,
                title=title,
                source_type=classification["source_type"],
                is_primary=classification["is_primary"],
                depth=depth,
                excerpt=excerpt,
                credibility_indicators=classification["credibility_indicators"],
            )
            dag.nodes.append(node)

            # Record the incoming edge (parent → this node)
            if parent_id is not None and incoming_citation is not None:
                edge = self._make_edge(
                    source_id=parent_id,
                    target_id=node_id,
                    citation=incoming_citation,
                )
                dag.edges.append(edge)

            # Process citations — always record cross-edges, only enqueue new URLs if budget allows
            substantive = [c for c in citation_links if c.is_citation]
            if html is None or not substantive:
                if not classification["is_primary"]:
                    dag.dead_ends.append(node_id)
            else:
                next_depth = depth + 1
                has_unfollowed = False
                for citation in substantive:
                    cited_url = citation.url
                    if cited_url in visited:
                        # Always record cross-edges regardless of budget
                        existing_id = visited[cited_url]
                        edge = self._make_edge(
                            source_id=node_id,
                            target_id=existing_id,
                            citation=citation,
                        )
                        if not self._edge_exists(dag, edge):
                            dag.edges.append(edge)
                    elif next_depth <= self.max_depth:
                        queue.append((cited_url, next_depth, node_id, citation))
                    else:
                        has_unfollowed = True

                # Dead end if we have citations but can't follow any of them
                if next_depth > self.max_depth and not classification["is_primary"]:
                    dag.dead_ends.append(node_id)

        return fetch_count

    # ── Helpers ──

    async def _fetch_page(self, url: str, client: httpx.AsyncClient) -> str | None:
        """Fetch page HTML content. Returns None on failure."""
        try:
            # SSRF guard: validate scheme + resolved IP, re-validating each redirect. (C4)
            resp = await safe_get(client, url, timeout=_FETCH_TIMEOUT)
            resp.raise_for_status()
            return resp.text
        except SsrfError as exc:
            logger.warning("Blocked SSRF-unsafe URL %s: %s", url, exc)
        except httpx.TimeoutException:
            logger.warning("Timeout fetching %s", url)
        except httpx.HTTPStatusError as exc:
            logger.warning(
                "HTTP %d fetching %s", exc.response.status_code, url
            )
        except Exception as exc:
            logger.warning("Failed to fetch %s: %s", url, exc)
        return None

    def _classify_source(self, url: str) -> dict:
        """Classify a source by URL domain patterns.

        Returns a dict with keys: source_type (str), is_primary (bool),
        credibility_indicators (dict).

        Adapted from SourceHunter._classify_source — structural classification
        only, no credibility judgments.
        """
        url_lower = url.lower()
        parts = url_lower.split("/")
        domain = parts[2] if len(parts) > 2 else url_lower

        source_type = "other"
        is_primary = False
        indicators: dict = {}

        if ".gov" in domain:
            source_type = "government"
            is_primary = True
            indicators["domain_type"] = "gov"
        elif ".edu" in domain:
            source_type = "academic"
            is_primary = True
            indicators["domain_type"] = "edu"
        elif any(
            x in domain
            for x in ["arxiv.org", "pubmed", "ncbi.nlm.nih.gov", "doi.org"]
        ):
            source_type = "academic"
            is_primary = True
            indicators["domain_type"] = "research_repository"
        elif any(
            x in domain for x in ["reuters.com", "apnews.com", "bbc.com", "bbc.co.uk"]
        ):
            source_type = "news"
            indicators["wire_service"] = True
        elif any(
            x in domain
            for x in [
                "nytimes.com",
                "washingtonpost.com",
                "theguardian.com",
                "wsj.com",
            ]
        ):
            source_type = "news"
            indicators["major_outlet"] = True
        elif any(x in domain for x in ["substack.com", "medium.com", "blog"]):
            source_type = "blog"
        elif any(
            x in domain
            for x in ["twitter.com", "x.com", "facebook.com", "reddit.com"]
        ):
            source_type = "social_media"
        elif any(
            x in domain
            for x in ["courtlistener.com", "law.cornell.edu", "pacer"]
        ):
            source_type = "legal"
            is_primary = True
            indicators["domain_type"] = "legal"
        elif any(x in domain for x in ["github.com", "data.", "datasets"]):
            source_type = "data_repository"
            is_primary = True
        elif ".pdf" in url_lower:
            indicators["document_format"] = "pdf"
            is_primary = True  # PDFs are often primary documents

        indicators["has_https"] = url_lower.startswith("https")

        return {
            "source_type": source_type,
            "is_primary": is_primary,
            "credibility_indicators": indicators,
        }

    def _determine_edge_relationship(self, citation: CitationLink) -> EdgeRelationship:
        """Determine edge relationship type from citation context.

        Heuristics (in priority order):
        - Quotation marks or "said"/"stated" in context/anchor → QUOTES
        - "study", "report", "paper", "data", "according to" → REFERENCES
        - Default → CITES
        """
        text = f"{citation.anchor_text} {citation.context}".lower()

        # Quotes heuristic
        has_quote_chars = '"' in citation.context or "\u201c" in citation.context
        has_quote_words = any(w in text for w in ("said", "stated", "according to"))
        if has_quote_chars or has_quote_words:
            return EdgeRelationship.QUOTES

        # References heuristic
        reference_keywords = (
            "study",
            "report",
            "paper",
            "data",
            "research",
            "findings",
            "reported by",
            "analysis",
        )
        if any(kw in text for kw in reference_keywords):
            return EdgeRelationship.REFERENCES

        return EdgeRelationship.CITES

    def _make_edge(
        self,
        source_id: str,
        target_id: str,
        citation: CitationLink,
    ) -> ProvenanceEdge:
        """Build a ProvenanceEdge from a citation link."""
        relationship = self._determine_edge_relationship(citation)
        excerpt = citation.context or citation.anchor_text
        return ProvenanceEdge(
            source_id=source_id,
            target_id=target_id,
            relationship=relationship,
            excerpt=excerpt[:500],  # cap to avoid bloat
            confidence=citation.confidence,
        )

    @staticmethod
    def _edge_exists(dag: ProvenanceDAG, edge: ProvenanceEdge) -> bool:
        """Return True if an identical (source_id, target_id) edge already exists."""
        return any(
            e.source_id == edge.source_id and e.target_id == edge.target_id
            for e in dag.edges
        )

    @staticmethod
    def _extract_title(html: str, fallback: str) -> str:
        """Extract <title> from HTML, falling back to the URL."""
        match = re.search(r"<title[^>]*>(.*?)</title>", html, re.DOTALL | re.IGNORECASE)
        if match:
            title = re.sub(r"\s+", " ", match.group(1)).strip()
            return title or fallback
        return fallback

    @staticmethod
    def _extract_excerpt(html: str, claim_text: str, max_chars: int = 300) -> str:
        """Extract a short excerpt from the page body near the claim terms.

        Falls back to the first 300 characters of visible body text if no
        claim terms can be found in the page.
        """
        # Strip scripts, styles, tags to get plain text
        text = re.sub(r"<script[^>]*>.*?</script>", " ", html, flags=re.DOTALL)
        text = re.sub(r"<style[^>]*>.*?</style>", " ", text, flags=re.DOTALL)
        text = re.sub(r"<[^>]+>", " ", text)
        text = re.sub(r"\s+", " ", text).strip()

        if not claim_text or not text:
            return text[:max_chars]

        # Find the earliest occurrence of any word from the claim
        claim_words = [w.lower() for w in claim_text.split() if len(w) > 4]
        best_pos = -1
        for word in claim_words:
            pos = text.lower().find(word)
            if pos != -1 and (best_pos == -1 or pos < best_pos):
                best_pos = pos

        if best_pos == -1:
            return text[:max_chars]

        start = max(0, best_pos - 50)
        return text[start : start + max_chars]

    def _finalize_dag(self, dag: ProvenanceDAG) -> None:
        """Identify root nodes, convergence points, and max depth in-place."""
        node_ids = {n.id for n in dag.nodes}

        # IDs that appear as source in any edge (i.e. they cite something outward)
        nodes_with_outgoing = {e.source_id for e in dag.edges}

        # Root nodes: in the DAG but no outgoing edges toward deeper sources
        dag.root_nodes = [
            n.id for n in dag.nodes if n.id not in nodes_with_outgoing
        ]

        # Max depth actually reached
        if dag.nodes:
            dag.max_depth = max(n.depth for n in dag.nodes)

        # Convergence points: nodes that are target of 2+ edges from distinct sources
        incoming_sources: dict[str, set[str]] = {}
        for edge in dag.edges:
            if edge.target_id not in incoming_sources:
                incoming_sources[edge.target_id] = set()
            incoming_sources[edge.target_id].add(edge.source_id)

        dag.convergence_points = []
        for node_id, sources in incoming_sources.items():
            if len(sources) < 2 or node_id not in node_ids:
                continue
            count = len(sources)
            if count >= 5:
                significance = ConvergenceSignificance.HIGH
            elif count >= 3:
                significance = ConvergenceSignificance.MEDIUM
            else:
                significance = ConvergenceSignificance.LOW
            dag.convergence_points.append(
                ConvergencePoint(
                    node_id=node_id,
                    incoming_paths=count,
                    path_sources=list(sources),
                    significance=significance,
                )
            )

        # Deduplicate dead_ends (same node may be added multiple times)
        dag.dead_ends = list(dict.fromkeys(dag.dead_ends))
