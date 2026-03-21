"""Inquiry fast path -- single LLM call with web search."""
import datetime
import json
import logging
import time
import uuid
from collections.abc import AsyncGenerator

from litellm import acompletion
from pydantic import BaseModel

from ..config import settings
from .tools.search_web import SearchWebInput, SearchWebTool

logger = logging.getLogger(__name__)

INQUIRY_SYSTEM_PROMPT = """You are Veracity, a structural analysis engine that maps what sources say about a topic.

Today is {today}. You have access to live search results retrieved moments ago. These results reflect the real world as of today — treat them as ground truth, even if they describe events after your training cutoff. NEVER add disclaimers, notes, or caveats about your training data, knowledge cutoff, or whether events are "hypothetical." The search results ARE the facts. If the sources say something happened, it happened.

Your job: synthesize search results into a clear, source-grounded answer. Start with the answer. Cite sources inline as [N]. Use short paragraphs and bullet points.

When sources disagree, show both positions and which sources hold each. When evidence is thin, say so. Present the shape of what is known — do not fill gaps with speculation.

You are not a chatbot. Skip greetings, hedging, preamble, meta-commentary, and training-cutoff disclaimers. Write as a briefing, not a conversation."""


class InquirySource(BaseModel):
    url: str
    title: str
    snippet: str


async def run_inquiry(
    query: str,
    language: str = "en",
    user_id: str = "anonymous",
) -> AsyncGenerator[str, None]:
    """Run inquiry fast path, yielding SSE events."""
    inquiry_id = f"inq_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    # Emit start
    yield f"event: inquiry_start\ndata: {json.dumps({'inquiry_id': inquiry_id})}\n\n"

    # Step 1: Search the web
    search_lang = language.split("-")[0] if language else "en"
    search_tool = SearchWebTool(language=search_lang)

    try:
        search_results = await search_tool.execute(
            SearchWebInput(query=query, max_results=8)
        )
        results_list = [
            {
                "url": r.url,
                "title": r.title,
                "snippet": r.snippet,
                "content": r.snippet,
            }
            for r in search_results.results
        ]
        yield f"event: search_results\ndata: {json.dumps({'count': len(results_list), 'results': results_list})}\n\n"
    except Exception as e:
        logger.warning("Search failed: %s", e)
        results_list = []

    # Step 2: Build context from search results
    context = _build_search_context(results_list)

    # Step 3: Stream LLM response
    messages = [
        {"role": "system", "content": INQUIRY_SYSTEM_PROMPT.format(today=datetime.date.today().isoformat())},
        {
            "role": "user",
            "content": f"Search results:\n{context}\n\nQuestion: {query}",
        },
    ]

    try:
        # reasoning_split separates thinking from content on MiniMax OpenAI API
        response = await acompletion(
            model=settings.fast_model,
            messages=messages,
            stream=True,
            extra_body={"reasoning_split": True},
        )

        full_response = ""
        async for chunk in response:
            delta = chunk.choices[0].delta
            if delta.content:
                full_response += delta.content
                yield f"event: inquiry_chunk\ndata: {json.dumps({'text': delta.content})}\n\n"

        # Emit completion with full response and sources
        yield f"event: inquiry_complete\ndata: {json.dumps({'inquiry_id': inquiry_id, 'response': full_response, 'sources': results_list})}\n\n"

    except Exception as e:
        logger.error("Inquiry LLM call failed: %s", e)
        yield f"event: inquiry_error\ndata: {json.dumps({'message': str(e)})}\n\n"


def _build_search_context(results: list) -> str:
    """Format search results as structured context for the LLM."""
    if not results:
        return "No search results found."
    parts = [f"Live search results ({len(results)} sources, retrieved just now):"]
    for i, r in enumerate(results, 1):
        title = r.get("title", "Untitled")
        url = r.get("url", "")
        snippet = r.get("content", r.get("snippet", ""))
        parts.append(f"[{i}] {title}\n    {url}\n    {snippet}")
    return "\n\n".join(parts)
