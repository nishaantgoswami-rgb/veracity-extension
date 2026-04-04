"""Citation link extractor for the Veracity provenance tracer.

Uses a two-pass approach to distinguish substantive citations from navigation,
advertising, and unrelated links on a page:

  1. Structural pass: parse HTML with stdlib html.parser, extract all <a> tags
     with surrounding context, then filter obvious non-citations structurally.
  2. LLM pass: send the remaining candidates (capped at 30) to the LLM in a
     single batch call, receiving a per-link classification.

Only stdlib is used for HTML parsing — no BeautifulSoup or lxml.
"""

import json
import logging
import re
from html.parser import HTMLParser
from urllib.parse import urljoin, urlparse

from ..config import settings
from ..llm_client import acomplete
from .models import CitationLink

logger = logging.getLogger(__name__)

# ── Structural filter constants ──

# URL patterns that are never substantive citations
_BLOCKED_URL_PATTERNS: tuple[str, ...] = (
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "adnxs.com",
    "amazon-adsystem.com",
    "moatads.com",
    "outbrain.com",
    "taboola.com",
    "scorecardresearch.com",
    "quantserve.com",
    "chartbeat.com",
    "krxd.net",
    "adsafeprotected.com",
    "facebook.com/sharer",
    "twitter.com/intent/tweet",
    "twitter.com/share",
    "x.com/intent/tweet",
    "linkedin.com/shareArticle",
    "reddit.com/submit",
    "pinterest.com/pin/create",
    "wa.me/",
    "api.whatsapp.com/send",
    "t.me/share",
)

# Anchor-text patterns that indicate social sharing / navigation (case-insensitive)
_NAV_ANCHOR_PATTERNS: re.Pattern = re.compile(
    r"^\s*(home|about|contact|subscribe|newsletter|advertise|login|sign in|"
    r"sign up|register|log in|log out|logout|privacy policy|terms of service|"
    r"terms and conditions|cookie policy|sitemap|rss|feed|share|tweet|"
    r"facebook|linkedin|instagram|youtube|tiktok|pinterest|reddit|"
    r"whatsapp|telegram|print|email this|send|back to top|skip to|"
    r"menu|navigation|search|go to|next|previous|older|newer|"
    r"read more|continue reading|more articles|related|tags?|categor)\s*$",
    re.IGNORECASE,
)

# Path segments that strongly indicate navigation rather than cited content
_NAV_PATH_SEGMENTS: frozenset[str] = frozenset({
    "tag", "tags", "category", "categories", "author", "authors",
    "page", "feed", "rss", "sitemap", "search", "login", "logout",
    "register", "signup", "subscribe", "contact", "about", "advertise",
    "privacy", "terms", "cookie", "newsletter",
})

# Maximum number of candidates to send to the LLM in one call
_MAX_CANDIDATES = 30


# ── Internal HTML parser ──


class _LinkExtractor(HTMLParser):
    """Minimal HTMLParser subclass that extracts <a> tags with context.

    It records a plain-text buffer of the page content so that each link's
    surrounding text (50-100 chars before and after) can be included when
    building candidates for LLM classification.
    """

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self._text_buffer: list[str] = []  # plain-text tokens as we parse
        self._current_href: str | None = None
        self._current_anchor_parts: list[str] = []
        self._in_anchor: bool = False
        # Each entry: {href, anchor_text, pre_context_idx}
        # pre_context_idx points into _text_buffer at the time the tag opened
        self._raw_links: list[dict] = []
        # Skip content inside <script>, <style>, <nav>, <footer>, <header>
        self._skip_depth: int = 0
        self._SKIP_TAGS: frozenset[str] = frozenset(
            {"script", "style", "nav", "footer", "header", "aside"}
        )

    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        # Self-closing tags (e.g. <nav/>) should not alter skip depth
        pass

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        tag_lower = tag.lower()
        if tag_lower in self._SKIP_TAGS:
            self._skip_depth += 1
            return
        if self._skip_depth:
            return
        if tag_lower == "a":
            attr_map = dict(attrs)
            href = attr_map.get("href") or ""
            self._current_href = href
            self._current_anchor_parts = []
            self._in_anchor = True
            # Record position in the text buffer so we can extract pre-context
            self._raw_links.append({
                "href": href,
                "anchor_text": "",
                "pre_context_idx": len(self._text_buffer),
                "post_context_idx": None,
            })

    def handle_endtag(self, tag: str) -> None:
        tag_lower = tag.lower()
        if tag_lower in self._SKIP_TAGS:
            if self._skip_depth:
                self._skip_depth -= 1
            return
        if self._skip_depth:
            return
        if tag_lower == "a" and self._in_anchor:
            anchor_text = " ".join(self._current_anchor_parts).strip()
            if self._raw_links:
                self._raw_links[-1]["anchor_text"] = anchor_text
                self._raw_links[-1]["post_context_idx"] = len(self._text_buffer)
            self._in_anchor = False
            self._current_href = None
            self._current_anchor_parts = []

    def handle_data(self, data: str) -> None:
        if self._skip_depth:
            return
        stripped = data.strip()
        if stripped:
            self._text_buffer.append(stripped)
            if self._in_anchor:
                self._current_anchor_parts.append(stripped)

    def get_links(self) -> list[dict]:
        """Return parsed links with reconstructed surrounding context."""
        full_text = " ".join(self._text_buffer)
        results: list[dict] = []

        # Build a positional map: token index → character offset in full_text
        token_offsets: list[int] = []
        pos = 0
        for token in self._text_buffer:
            # find next occurrence of token from current pos
            idx = full_text.find(token, pos)
            if idx == -1:
                idx = pos
            token_offsets.append(idx)
            pos = idx + len(token)

        def _char_offset(token_idx: int) -> int:
            if not token_offsets or token_idx >= len(token_offsets):
                return len(full_text)
            return token_offsets[token_idx]

        for link in self._raw_links:
            pre_idx = link["pre_context_idx"]
            post_idx = link["post_context_idx"]

            pre_char = _char_offset(pre_idx)
            post_char = _char_offset(post_idx) if post_idx is not None else pre_char

            pre_context = full_text[max(0, pre_char - 100):pre_char].strip()
            post_context = full_text[post_char:post_char + 100].strip()

            results.append({
                "href": link["href"],
                "anchor_text": link["anchor_text"],
                "context": f"{pre_context} [...] {post_context}".strip(),
            })

        return results


# ── Main extractor class ──


class CitationExtractor:
    """Extract citation links from HTML content.

    Uses a two-pass approach:
    1. Structural pass: parse HTML, extract all <a> tags with context
    2. LLM pass: classify which links are citations vs navigation/ads
    """

    def __init__(self) -> None:
        # Prefer fast_model for classification (cheaper, sufficient task)
        self.model = settings.fast_model

    async def extract_citations(
        self,
        html: str,
        page_url: str,
        claim_context: str = "",
    ) -> list[CitationLink]:
        """Extract and classify citation links from an HTML page.

        Args:
            html: Raw HTML content of the page.
            page_url: Absolute URL of the page (used for relative URL resolution).
            claim_context: Optional claim text to help the LLM prioritise
                           links relevant to what is being traced.

        Returns:
            List of CitationLink objects with LLM-assigned is_citation flags.
        """
        raw_links = self._parse_links(html, page_url)
        candidates = self._filter_obvious_non_citations(raw_links, page_url)

        if not candidates:
            logger.debug(
                "No citation candidates remain after structural filtering for %s",
                page_url,
            )
            return []

        # Cap candidates to limit LLM cost
        if len(candidates) > _MAX_CANDIDATES:
            logger.debug(
                "Capping %d candidates to %d for LLM classification on %s",
                len(candidates), _MAX_CANDIDATES, page_url,
            )
            candidates = candidates[:_MAX_CANDIDATES]

        return await self._classify_with_llm(candidates, claim_context)

    # ── Pass 1: Structural parsing ──

    def _parse_links(self, html: str, page_url: str) -> list[dict]:
        """Parse all <a href> tags from HTML, resolving relative URLs.

        Returns a list of dicts with keys: url, anchor_text, context.
        Links inside <nav>, <footer>, <header>, <aside>, <script>, <style>
        are skipped by the parser.
        """
        extractor = _LinkExtractor()
        try:
            extractor.feed(html)
        except Exception:
            logger.exception("HTML parsing failed; returning empty link list")
            return []

        raw = extractor.get_links()
        links: list[dict] = []
        for item in raw:
            href = (item["href"] or "").strip()
            if not href:
                continue
            resolved = urljoin(page_url, href)
            links.append({
                "url": resolved,
                "anchor_text": item["anchor_text"],
                "context": item["context"],
            })

        logger.debug("Extracted %d raw links from %s", len(links), page_url)
        return links

    # ── Pass 1 continued: Structural filtering ──

    def _filter_obvious_non_citations(
        self, links: list[dict], page_url: str
    ) -> list[dict]:
        """Remove links that are structurally identifiable as non-citations.

        Filtered categories:
        - Anchor-only links (#section)
        - javascript: pseudo-URLs
        - Same-domain navigation (based on path segment heuristics)
        - Known ad/tracking/social-share domains
        - Empty or blank anchor text with no context
        """
        page_domain = urlparse(page_url).netloc.lower()
        seen_urls: set[str] = set()
        kept: list[dict] = []

        for link in links:
            url = link["url"]
            anchor = link["anchor_text"].strip()

            # Deduplicate by URL (add immediately so filtered URLs are also deduped)
            if url in seen_urls:
                continue
            seen_urls.add(url)

            parsed = urlparse(url)

            # Drop anchor-only and javascript: links
            if not parsed.scheme or parsed.scheme in ("javascript",):
                continue
            if url.startswith("#") or (not parsed.netloc and not parsed.path):
                continue

            # Drop non-http(s) schemes (mailto, tel, ftp, etc.)
            if parsed.scheme not in ("http", "https"):
                continue

            # Drop known ad/tracking/sharing domains
            link_domain = parsed.netloc.lower()
            if any(blocked in link_domain for blocked in _BLOCKED_URL_PATTERNS):
                continue
            if any(blocked in url for blocked in _BLOCKED_URL_PATTERNS):
                continue

            # Drop navigation path segments for same-domain links
            same_domain = (
                link_domain == page_domain
                or link_domain == f"www.{page_domain}"
                or f"www.{link_domain}" == page_domain
            )
            if same_domain:
                path_parts = [p for p in parsed.path.strip("/").split("/") if p]
                if path_parts and path_parts[0].lower() in _NAV_PATH_SEGMENTS:
                    continue

            # Drop links whose anchor text matches obvious navigation patterns
            if anchor and _NAV_ANCHOR_PATTERNS.match(anchor):
                continue

            kept.append(link)

        logger.debug(
            "After structural filtering: %d/%d links remain for %s",
            len(kept), len(links), page_url,
        )
        return kept

    # ── Pass 2: LLM classification ──

    async def _classify_with_llm(
        self, candidates: list[dict], claim_context: str
    ) -> list[CitationLink]:
        """Classify candidate links as citations or not using a single LLM call.

        Follows the JSON parsing pattern from claim_verifier.py:
        strip markdown code fences, parse JSON, handle errors gracefully.

        Returns a list of CitationLink objects. On LLM failure, returns an
        empty list rather than raising.
        """
        # Build the numbered candidate list for the prompt
        candidate_lines: list[str] = []
        for i, c in enumerate(candidates, start=1):
            candidate_lines.append(
                f"{i}. URL: {c['url']}\n"
                f"   Anchor text: {c['anchor_text'] or '(none)'}\n"
                f"   Context: {c['context'] or '(none)'}"
            )
        candidates_text = "\n\n".join(candidate_lines)

        claim_instruction = ""
        if claim_context:
            claim_instruction = (
                f"\n\nThe page is being traced for this specific claim:\n"
                f'"{claim_context}"\n'
                f"Prioritise links that are likely relevant to this claim — "
                f"but still classify ALL links in the list."
            )

        system_prompt = (
            "You are identifying citation links in web pages. "
            "A citation link is one that references source material: studies, reports, "
            "academic papers, government documents, other news articles, or any document "
            "that provides evidence or attribution for a claim. "
            "Navigation links, sharing buttons, related-article carousels, "
            "social media profile links, and advertisements are NOT citations. "
            "You must classify every link in the provided list."
        )

        user_prompt = f"""Below is a numbered list of hyperlinks extracted from a web page.
Classify each one as a citation (is_citation: true) or not (is_citation: false).

LINKS:
{candidates_text}{claim_instruction}

Return a JSON array — one object per link, in the same order:
[
  {{
    "index": 1,
    "url": "...",
    "is_citation": true,
    "confidence": 0.0-1.0,
    "reasoning": "brief one-line reason"
  }},
  ...
]

Return ONLY the JSON array, no surrounding text."""

        try:
            response = await acomplete(
                model=self.model,
                messages=[
                    {"role": "system", "content": system_prompt},
                    {"role": "user", "content": user_prompt},
                ],
                temperature=0.1,
            )

            content = response.choices[0].message.content or "[]"
            content = content.strip()

            # Strip markdown code fences (matches claim_verifier.py pattern)
            if content.startswith("```"):
                content = content.split("\n", 1)[1] if "\n" in content else content[3:]
            if content.endswith("```"):
                content = content[:-3]
            content = content.strip()

            data = json.loads(content)
            if not isinstance(data, list):
                logger.warning("LLM returned non-list JSON for citation classification")
                return []

            # Build a lookup by index for resilience against reordering
            result_by_index: dict[int, dict] = {}
            for item in data:
                idx = item.get("index")
                if idx is not None:
                    result_by_index[int(idx)] = item

            citation_links: list[CitationLink] = []
            for i, candidate in enumerate(candidates, start=1):
                llm_result = result_by_index.get(i, {})
                citation_links.append(
                    CitationLink(
                        url=candidate["url"],
                        anchor_text=candidate["anchor_text"],
                        context=candidate["context"],
                        is_citation=bool(llm_result.get("is_citation", False)),
                        confidence=float(llm_result.get("confidence", 0.5)),
                    )
                )

            logger.debug(
                "LLM classified %d candidates; %d marked as citations",
                len(citation_links),
                sum(1 for c in citation_links if c.is_citation),
            )
            return citation_links

        except json.JSONDecodeError as exc:
            logger.warning("Failed to parse LLM citation classification response: %s", exc)
            return []
        except Exception as exc:
            logger.warning("LLM citation classification call failed: %s", exc)
            return []
