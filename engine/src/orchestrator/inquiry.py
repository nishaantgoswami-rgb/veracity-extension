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
from ..repositories.inquiry_repo import InquiryRepository
from .tools.search_web import SearchWebInput, SearchWebTool

logger = logging.getLogger(__name__)

INQUIRY_SYSTEM_PROMPT = (
    "You are Veracity, a structural analysis engine that maps what sources "
    "say about a topic.\n"
    "\n"
    "Today is {today}. You have access to live search results retrieved "
    "moments ago. These results reflect the real world as of today — treat "
    "them as ground truth, even if they describe events after your training "
    "cutoff. NEVER add disclaimers, notes, or caveats about your training "
    "data, knowledge cutoff, or whether events are \"hypothetical.\" The "
    "search results ARE the facts. If the sources say something happened, "
    "it happened.\n"
    "\n"
    "Your job: synthesize search results into a clear, source-grounded "
    "answer. Start with the answer. Cite sources inline as [N]. Use short "
    "paragraphs and bullet points.\n"
    "\n"
    "When sources disagree, show both positions and which sources hold each. "
    "When evidence is thin, say so. Present the shape of what is known — "
    "do not fill gaps with speculation.\n"
    "\n"
    "You are not a chatbot. Skip greetings, hedging, preamble, "
    "meta-commentary, and training-cutoff disclaimers. Write as a briefing, "
    "not a conversation."
)


class InquirySource(BaseModel):
    url: str
    title: str
    snippet: str


async def run_inquiry(
    query: str,
    language: str = "en",
    user_id: str = "anonymous",
    inquiry_id: str | None = None,
    repo: InquiryRepository | None = None,
) -> AsyncGenerator[str, None]:
    """Run inquiry fast path, yielding SSE events.

    Args:
        query: The inquiry question.
        language: Language code (e.g., "en", "es-ES").
        user_id: User identifier for multi-tenancy.
        inquiry_id: Optional existing inquiry ID. Generated if None.
        repo: Optional InquiryRepository for Postgres persistence.
              If None, runs without persistence (graceful degradation).
    """
    if inquiry_id is None:
        inquiry_id = f"inq_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    # Persist inquiry start (guarded by try/except per spec)
    if repo:
        try:
            await repo.create_inquiry(inquiry_id, user_id, query, language)
        except Exception:
            logger.warning("Failed to persist inquiry start", exc_info=True)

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
        # Persist search completion
        if repo:
            try:
                await repo.update_status(inquiry_id, user_id, "searching")
            except Exception:
                logger.warning(
                    "Failed to update inquiry status to searching",
                    exc_info=True,
                )

        payload = {"count": len(results_list), "results": results_list}
        yield f"event: search_results\ndata: {json.dumps(payload)}\n\n"

        # Persist search results received (transition to streaming phase)
        if repo:
            try:
                await repo.update_status(inquiry_id, user_id, "streaming")
            except Exception:
                logger.warning(
                    "Failed to update inquiry status to streaming",
                    exc_info=True,
                )

    except Exception as e:
        logger.warning("Search failed: %s", e)
        results_list = []
        # Persist search error if repo is available
        if repo:
            try:
                await repo.update_status(
                    inquiry_id,
                    user_id,
                    "error",
                    error_message=f"Search failed: {e}",
                )
            except Exception:
                logger.warning(
                    "Failed to update inquiry status on search error",
                    exc_info=True,
                )

    # Step 2: Build context from search results
    context = _build_search_context(results_list)

    # Persist the query message before LLM call
    if repo:
        try:
            msg_id = f"msg_{int(time.time())}_{uuid.uuid4().hex[:6]}"
            await repo.save_message(
                inquiry_id,
                user_id,
                msg_id,
                "query",
                {
                    "query": query,
                    "language": language,
                    "sources_count": len(results_list),
                },
            )
        except Exception:
            logger.warning("Failed to persist query message", exc_info=True)

    # Step 3: Stream LLM response
    system_msg = {
        "role": "system",
        "content": INQUIRY_SYSTEM_PROMPT.format(
            today=datetime.date.today().isoformat()
        ),
    }
    user_msg = {
        "role": "user",
        "content": f"Search results:\n{context}\n\nQuestion: {query}",
    }
    messages = [system_msg, user_msg]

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
                yield (
                    f"event: inquiry_chunk\n"
                    f"data: {json.dumps({'text': delta.content})}\n\n"
                )

        # Persist completion: update status and save response message
        if repo:
            try:
                await repo.update_status(
                    inquiry_id,
                    user_id,
                    "complete",
                    response_text=full_response,
                    sources=results_list,
                )
            except Exception:
                logger.warning(
                    "Failed to persist inquiry completion",
                    exc_info=True,
                )
            try:
                msg_id = f"msg_{int(time.time())}_{uuid.uuid4().hex[:6]}"
                await repo.save_message(
                    inquiry_id,
                    user_id,
                    msg_id,
                    "chat",
                    {"response": full_response, "sources": results_list},
                )
            except Exception:
                logger.warning(
                    "Failed to persist response message",
                    exc_info=True,
                )

        # Emit completion with full response and sources
        payload = {
            "inquiry_id": inquiry_id,
            "response": full_response,
            "sources": results_list,
        }
        yield f"event: inquiry_complete\ndata: {json.dumps(payload)}\n\n"

    except Exception as e:
        logger.error("Inquiry LLM call failed: %s", e)

        # Persist error status
        if repo:
            try:
                await repo.update_status(
                    inquiry_id, user_id, "error", error_message=str(e)
                )
            except Exception:
                logger.warning(
                    "Failed to persist inquiry error",
                    exc_info=True,
                )

        yield f"event: inquiry_error\ndata: {json.dumps({'message': str(e)})}\n\n"


def _build_search_context(results: list) -> str:
    """Format search results as structured context for the LLM."""
    if not results:
        return "No search results found."
    parts = [
        f"Live search results ({len(results)} sources, retrieved just now):"
    ]
    for i, r in enumerate(results, 1):
        title = r.get("title", "Untitled")
        url = r.get("url", "")
        snippet = r.get("content", r.get("snippet", ""))
        parts.append(f"[{i}] {title}\n    {url}\n    {snippet}")
    return "\n\n".join(parts)
