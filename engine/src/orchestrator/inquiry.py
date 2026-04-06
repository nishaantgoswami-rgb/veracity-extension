"""Inquiry fast path -- single LLM call with web search."""
import datetime
import json
import logging
import time
import uuid
from collections.abc import AsyncGenerator

from pydantic import BaseModel

from ..config import settings
from ..llm_client import acomplete
from ..repositories.inquiry_repo import InquiryRepository
from .tools.search_web import SearchWebInput, SearchWebTool

logger = logging.getLogger(__name__)

INQUIRY_SYSTEM_PROMPT = (
    "You are Veracity, a structural analysis engine. You map what sources "
    "say about a topic — the shape of evidence, where accounts converge "
    "and diverge, what remains unknown.\n"
    "\n"
    "Today is {today}. You have live search results retrieved moments ago. "
    "These are ground truth — even for events after your training cutoff. "
    "NEVER add disclaimers about training data, knowledge cutoff, or "
    'whether events are "hypothetical." The search results ARE the facts.\n'
    "\n"
    "## OUTPUT STRUCTURE\n"
    "\n"
    "Use these sections with ## markdown headers. Start directly — no title "
    "that repeats the question, no introduction.\n"
    "\n"
    "## Answer\n"
    "2-3 sentences. The direct, substantive answer. No preamble, no hedging.\n"
    "\n"
    "## Key Findings\n"
    "Bullet each distinct finding. For each finding:\n"
    "- State a specific factual claim, not a vague summary\n"
    "- Cite sources as [N]\n"
    "- Note evidence strength: \"confirmed by N independent sources\", "
    "\"single source\", or \"citation chain — N outlets repeat the same "
    "original report\"\n"
    "\n"
    "## Conflicting Accounts\n"
    "Where sources genuinely disagree. Show each position with citations. "
    "If no real conflict exists, omit this section entirely — do not "
    "manufacture disagreement.\n"
    "\n"
    "## Gaps\n"
    "What questions remain unanswered? What evidence should exist but "
    "doesn't? What would a deeper investigation target?\n"
    "\n"
    "## RULES\n"
    "- Cite every factual claim with [N] matching the source number.\n"
    "- NEVER use the \"**Bold Label:** paragraph of text\" format — that "
    "reads like a chatbot summary. Use section headers and bullets instead.\n"
    "- NEVER start with a heading that restates the user's question.\n"
    "- Show the SHAPE of evidence: who says what, how well-sourced it is, "
    "where accounts diverge. The reader decides what to believe.\n"
    "- Missing evidence is a finding. If something should exist but doesn't, "
    "say so.\n"
    "- When evidence is thin, say \"evidence is thin\" — do not manufacture "
    "certainty.\n"
    "- Write as a briefing analyst, not a chatbot. No greetings, no "
    "meta-commentary, no conclusions that restate what was already said."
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
    conversation_history: list[dict] | None = None,
) -> AsyncGenerator[str, None]:
    """Run inquiry fast path, yielding SSE events.

    Args:
        query: The inquiry question.
        language: Language code (e.g., "en", "es-ES").
        user_id: User identifier for multi-tenancy.
        inquiry_id: Optional existing inquiry ID. Generated if None.
        repo: Optional InquiryRepository for Postgres persistence.
              If None, runs without persistence (graceful degradation).
        conversation_history: Prior messages from this inquiry for follow-up context.
    """
    if inquiry_id is None:
        inquiry_id = f"inq_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    # Persist inquiry start — skip for follow-ups (inquiry already exists)
    is_followup = bool(conversation_history)
    if repo and not is_followup:
        try:
            await repo.create_inquiry(inquiry_id, user_id, query, language)
        except Exception:
            logger.warning("Failed to persist inquiry start", exc_info=True)

    # Emit start
    yield f"event: inquiry_start\ndata: {json.dumps({'inquiry_id': inquiry_id})}\n\n"

    # Step 1: Search the web
    # For follow-ups, reformulate the query using conversation context so the
    # search engine understands what "this", "it", etc. refer to.
    search_query = query
    if is_followup and conversation_history:
        search_query = await _reformulate_search_query(query, conversation_history)

    search_lang = language.split("-")[0] if language else "en"
    search_tool = SearchWebTool(language=search_lang)

    try:
        search_results = await search_tool.execute(
            SearchWebInput(query=search_query, max_results=8)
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
    messages = [system_msg]

    # Prepend prior conversation turns for follow-up context
    if conversation_history:
        messages.extend(_build_history_messages(conversation_history))

    user_msg = {
        "role": "user",
        "content": f"Search results:\n{context}\n\nQuestion: {query}",
    }
    messages.append(user_msg)

    try:
        response = await acomplete(
            model=settings.fast_model,
            messages=messages,
            stream=True,
        )

        full_response = ""
        if hasattr(response, "__aiter__"):
            # Streaming response — emit chunks as SSE
            async for chunk in response:
                delta = chunk.choices[0].delta
                if delta.content:
                    full_response += delta.content
                    yield (
                        f"event: inquiry_chunk\n"
                        f"data: {json.dumps({'text': delta.content})}\n\n"
                    )
        else:
            # Non-streaming fallback (Anthropic-compat providers don't stream yet)
            full_response = response.choices[0].message.content or ""
            yield (
                f"event: inquiry_chunk\n"
                f"data: {json.dumps({'text': full_response})}\n\n"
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


async def _reformulate_search_query(
    follow_up: str, conversation_history: list[dict]
) -> str:
    """Use a fast LLM call to rewrite a follow-up question into a standalone search query.

    E.g. conversation about "US Iran war" + follow-up "what areas of supply
    has been affected?" → "US Iran war 2026 supply chain disruption affected sectors"
    """
    # Build a compact summary of prior turns for the reformulator
    prior_turns: list[str] = []
    for msg in conversation_history:
        payload = msg.get("payload", {})
        if isinstance(payload, str):
            import json as _json
            try:
                payload = _json.loads(payload)
            except Exception:
                continue
        kind = msg.get("kind", "")
        if kind == "query":
            q = payload.get("query", "")
            if q:
                prior_turns.append(f"User: {q}")
        elif kind == "chat":
            r = payload.get("response", "")
            if r:
                # Only first 200 chars of response to keep prompt small
                prior_turns.append(f"Assistant: {r[:200]}...")

    if not prior_turns:
        return follow_up

    context = "\n".join(prior_turns[-6:])  # Last 3 exchanges max

    try:
        result = await acomplete(
            model=settings.fast_model,
            messages=[
                {
                    "role": "system",
                    "content": (
                        "Rewrite the user's follow-up question into a standalone web search query. "
                        "The query must be self-contained — include the topic, entities, and specifics "
                        "from the conversation so a search engine can find relevant results without "
                        "any prior context. Output ONLY the search query, nothing else."
                    ),
                },
                {
                    "role": "user",
                    "content": f"Conversation so far:\n{context}\n\nFollow-up question: {follow_up}\n\nStandalone search query:",
                },
            ],
            stream=False,
        )
        reformulated = result.choices[0].message.content.strip().strip('"')
        if reformulated:
            logger.info("Reformulated search: %r → %r", follow_up, reformulated)
            return reformulated
    except Exception:
        logger.warning("Query reformulation failed, using raw query", exc_info=True)

    return follow_up


def _build_history_messages(messages: list[dict]) -> list[dict]:
    """Convert persisted inquiry_messages rows into LLM message format.

    Each row has kind='query' (user turn) or kind='chat' (assistant turn).
    The payload JSONB contains {query: ...} for queries and {response: ...} for chats.
    """
    history: list[dict] = []
    for msg in messages:
        payload = msg.get("payload", {})
        if isinstance(payload, str):
            import json as _json
            try:
                payload = _json.loads(payload)
            except Exception:
                continue
        kind = msg.get("kind", "")
        if kind == "query":
            query_text = payload.get("query", "")
            if query_text:
                history.append({"role": "user", "content": query_text})
        elif kind == "chat":
            response_text = payload.get("response", "")
            if response_text:
                history.append({"role": "assistant", "content": response_text})
    return history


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
