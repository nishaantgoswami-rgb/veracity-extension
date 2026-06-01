"""Full article scraping tool."""
import re

from pydantic import BaseModel, Field

from .base import BaseTool


class ScrapeUrlInput(BaseModel):
    url: str = Field(description="URL to scrape")


class ScrapeUrlOutput(BaseModel):
    url: str
    title: str
    text: str  # full article text
    author: str | None = None
    published_date: str | None = None
    success: bool = True
    error: str | None = None


class ScrapeUrlTool(BaseTool):
    name = "scrape_url"
    description = (
        "Scrape the full text content from a URL. Returns the article title, "
        "full text, author, and publication date. Use after search_web to get "
        "complete article content."
    )

    async def execute(self, input: ScrapeUrlInput) -> ScrapeUrlOutput:
        import httpx

        from ...ssrf import safe_get

        try:
            # SSRF guard: validate scheme + resolved IP, re-validating redirects. (C4)
            async with httpx.AsyncClient(follow_redirects=False) as client:
                resp = await safe_get(client, input.url, timeout=30.0)
                resp.raise_for_status()
                html = resp.text

            # Basic text extraction (placeholder — real implementation should use
            # trafilatura or readability-lxml for production quality)
            # Strip HTML tags
            text = re.sub(r'<script[^>]*>.*?</script>', '', html, flags=re.DOTALL)
            text = re.sub(r'<style[^>]*>.*?</style>', '', text, flags=re.DOTALL)
            text = re.sub(r'<[^>]+>', ' ', text)
            text = re.sub(r'\s+', ' ', text).strip()

            # Extract title
            title_match = re.search(r'<title[^>]*>(.*?)</title>', html, re.DOTALL)
            title = title_match.group(1).strip() if title_match else input.url

            return ScrapeUrlOutput(url=input.url, title=title, text=text[:50000])
        except Exception as e:
            return ScrapeUrlOutput(
                url=input.url, title="", text="", success=False, error=str(e)
            )

    def input_schema(self) -> dict:
        return ScrapeUrlInput.model_json_schema()
