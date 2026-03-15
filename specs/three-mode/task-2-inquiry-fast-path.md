# Task 2: Inquiry Mode Fast Path (Search)

## Overview

The current investigation engine runs a full Chief->Assistant->Junior->Synthesizer->Critic pipeline for ALL queries. This task adds a **fast path** for Inquiry mode: a direct LLM call with web search, no agent hierarchy. Think Perplexity-style -- user asks a question, gets a sourced answer in 2-3 seconds.

## Dependencies

- Task 1 (rename threads to inquiries) must be complete.

## Architecture

```
User query
    |
    v
[Inquiry Fast Path]  -- NOT the investigation pipeline
    |
    +-- LLM call (FAST_MODEL = minimax/MiniMax-M2.5-highspeed)
    |     |
    |     +-- SearXNG web search tool
    |     +-- Optional: follow-up search
    |
    v
Streamed response (SSE)
```

The key insight: Inquiry mode is a **single LLM call with tool use**, not a multi-agent pipeline. It uses the `FAST_MODEL` for speed.

## Backend Changes (Python Engine)

### New endpoint: `POST /api/v1/inquiry`

**File to create:** `engine/src/api/inquiry.py`

```python
from fastapi import APIRouter, Request
from fastapi.responses import StreamingResponse
from pydantic import BaseModel
from ..config import settings

router = APIRouter()

class InquiryRequest(BaseModel):
    query: str
    user_id: str | None = None
    language: str = "en"

@router.post("/inquiry")
async def inquiry(request: InquiryRequest):
    """Fast path: LLM + web search, streamed response."""
    return StreamingResponse(
        run_inquiry(request),
        media_type="text/event-stream",
        headers={
            "Cache-Control": "no-cache",
            "Connection": "keep-alive",
            "X-Accel-Buffering": "no",
        },
    )
```

### Inquiry runner

**File to create:** `engine/src/orchestrator/inquiry.py`

```python
"""Inquiry fast path -- single LLM call with web search."""
import json
import logging
from collections.abc import AsyncGenerator
from litellm import acompletion
from ..config import settings
from .tools.search import search_web  # reuse existing SearXNG tool

logger = logging.getLogger(__name__)

INQUIRY_SYSTEM_PROMPT = """You are Veracity, a fact-checking research assistant.
Answer the user's question accurately and concisely.
Use the search tool to find current information when needed.
Always cite your sources inline using [Source Title](URL) format.
Be direct -- no fluff, no hedging unless genuinely uncertain.
If you cannot verify something, say so explicitly."""

async def run_inquiry(request) -> AsyncGenerator[str, None]:
    """Run inquiry fast path, yielding SSE events."""
    inquiry_id = f"inq_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    # Emit start
    yield f"event: inquiry_start\ndata: {json.dumps({'inquiry_id': inquiry_id})}\n\n"

    # Step 1: Search the web
    search_lang = (request.language or "en").split("-")[0]
    try:
        search_results = await search_web(request.query, language=search_lang, num_results=8)
        yield f"event: search_results\ndata: {json.dumps({'count': len(search_results), 'results': search_results})}\n\n"
    except Exception as e:
        logger.warning("Search failed: %s", e)
        search_results = []

    # Step 2: Build context from search results
    context = _build_search_context(search_results)

    # Step 3: Stream LLM response
    messages = [
        {"role": "system", "content": INQUIRY_SYSTEM_PROMPT},
        {"role": "user", "content": f"Search results:\n{context}\n\nQuestion: {request.query}"},
    ]

    try:
        response = await acompletion(
            model=settings.fast_model,
            messages=messages,
            stream=True,
        )

        full_response = ""
        async for chunk in response:
            delta = chunk.choices[0].delta
            if delta.content:
                full_response += delta.content
                yield f"event: inquiry_chunk\ndata: {json.dumps({'text': delta.content})}\n\n"

        # Emit completion with full response and sources
        yield f"event: inquiry_complete\ndata: {json.dumps({'inquiry_id': inquiry_id, 'response': full_response, 'sources': search_results})}\n\n"

    except Exception as e:
        logger.error("Inquiry LLM call failed: %s", e)
        yield f"event: inquiry_error\ndata: {json.dumps({'message': str(e)})}\n\n"


def _build_search_context(results: list) -> str:
    """Format search results as context for the LLM."""
    if not results:
        return "No search results available."
    parts = []
    for i, r in enumerate(results, 1):
        title = r.get("title", "Untitled")
        url = r.get("url", "")
        snippet = r.get("content", r.get("snippet", ""))
        parts.append(f"[{i}] {title}\nURL: {url}\n{snippet}")
    return "\n\n".join(parts)
```

### Register the router

**File to modify:** `engine/src/api/__init__.py` (or wherever the FastAPI app includes routers)

Add:
```python
from .inquiry import router as inquiry_router
router.include_router(inquiry_router)
```

### Reuse existing search tool

The investigation engine already has SearXNG search tools in `engine/src/orchestrator/tools/`. The inquiry runner should import and reuse the same search function rather than reimplementing it. Look for the existing search implementation at:
- `engine/src/orchestrator/tools/search.py`
- `engine/src/orchestrator/tools/registry.py`

If the existing search tool is tightly coupled to the Junior agent (e.g., requires a `ToolRegistry` context), extract the core search function into a standalone async function that can be called directly.

## Rust API Changes

### Proxy the new endpoint

**File to modify:** `crates/api/src/routes/api/mod.rs` and/or `crates/api/src/routes/api/investigate.rs`

Add a new route that proxies to the engine:

```rust
// In the api router
.route("/inquiry", post(inquiry_handler))

async fn inquiry_handler(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(body): Json<InquiryRequest>,
) -> Result<impl IntoResponse, AppError> {
    // Proxy to investigation engine
    let engine_url = format!(
        "{}/api/v1/inquiry",
        state.config.investigation_engine_url
    );

    let resp = state.investigation_client
        .post(&engine_url)
        .json(&body)
        .send()
        .await?;

    // Stream SSE response back to client
    let stream = resp.bytes_stream();
    Ok(Response::builder()
        .header("Content-Type", "text/event-stream")
        .header("Cache-Control", "no-cache")
        .body(Body::from_stream(stream))?)
}

#[derive(Deserialize)]
struct InquiryRequest {
    query: String,
    user_id: Option<String>,
    language: Option<String>,
}
```

**Pattern reference:** Look at how the existing `/api/investigate` endpoint proxies to the engine in `crates/api/src/routes/api/investigate.rs`. Follow the same pattern for SSE streaming proxy.

## Frontend Changes

### New API function

**File to create:** `crates/desktop/ui/src/lib/api/inquiry.ts`

```typescript
import { getAccessToken } from '../stores/auth';

const API_BASE = '/api';

export interface InquirySource {
  url: string;
  title: string;
  snippet?: string;
}

export interface InquiryStreamCallbacks {
  onStart?: (inquiryId: string) => void;
  onSearchResults?: (results: InquirySource[]) => void;
  onChunk?: (text: string) => void;
  onComplete?: (response: string, sources: InquirySource[]) => void;
  onError?: (message: string) => void;
}

export function streamInquiry(
  query: string,
  callbacks: InquiryStreamCallbacks,
  language: string = 'en'
): { abort: () => void; done: Promise<void> } {
  const token = getAccessToken();
  const abortController = new AbortController();

  const done = (async () => {
    try {
      const resp = await fetch(`${API_BASE}/inquiry`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'text/event-stream',
          ...(token ? { Authorization: `Bearer ${token}` } : {}),
        },
        body: JSON.stringify({ query, language }),
        signal: abortController.signal,
      });

      if (!resp.ok) {
        callbacks.onError?.(`Request failed: ${resp.statusText}`);
        return;
      }

      // Parse SSE stream (same pattern as investigation.ts)
      const reader = resp.body?.getReader();
      if (!reader) { callbacks.onError?.('No response body'); return; }

      const decoder = new TextDecoder();
      let buffer = '';

      while (true) {
        const { done: readerDone, value } = await reader.read();
        if (readerDone) break;

        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split('\n');
        buffer = lines.pop() ?? '';

        let currentEvent = '';
        let currentData = '';

        for (const line of lines) {
          if (line.startsWith('event: ')) {
            currentEvent = line.slice(7).trim();
          } else if (line.startsWith('data: ')) {
            currentData = line.slice(6);
          } else if (line === '' && currentEvent) {
            try {
              const data = JSON.parse(currentData);
              switch (currentEvent) {
                case 'inquiry_start':
                  callbacks.onStart?.(data.inquiry_id);
                  break;
                case 'search_results':
                  callbacks.onSearchResults?.(data.results);
                  break;
                case 'inquiry_chunk':
                  callbacks.onChunk?.(data.text);
                  break;
                case 'inquiry_complete':
                  callbacks.onComplete?.(data.response, data.sources);
                  break;
                case 'inquiry_error':
                  callbacks.onError?.(data.message);
                  break;
              }
            } catch { /* skip malformed */ }
            currentEvent = '';
            currentData = '';
          }
        }
      }
    } catch (err) {
      if ((err as Error).name !== 'AbortError') {
        callbacks.onError?.(`Stream error: ${(err as Error).message}`);
      }
    }
  })();

  return { abort: () => abortController.abort(), done };
}
```

### Update InquiryView (was ThreadView)

**File to modify:** `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte` (after task 1 rename)

When the user submits a query in an inquiry:

1. Call `streamInquiry()` instead of `investigate()` from `investigation.ts`
2. Display the response as a **chat message** -- streaming text with inline source citations
3. Do NOT show `InlineProgress` / organism visualization for inquiry mode
4. Do NOT show depth selector (quick/standard/deep) -- inquiries are always fast

The message flow for inquiries:

```
User types query
  -> Add QueryMessage to inquiry (without depth badge)
  -> Call streamInquiry()
  -> As chunks arrive, build up a response message
  -> On complete, add as a simple text response message
```

### New message type for inquiry responses

**File to modify:** `crates/desktop/ui/src/lib/types/inquiry.ts` (after task 1)

Add a new message kind for inquiry chat responses:

```typescript
export interface InquiryChatMessage {
  kind: 'chat';
  id: string;
  text: string;
  sources: Array<{ url: string; title: string; snippet?: string }>;
  ts: number;
  isStreaming?: boolean;
}

// Update the union
export type InquiryMessage =
  | QueryMessage
  | ProgressMessage
  | ResultMessage
  | ErrorMessage
  | InquiryChatMessage;  // NEW
```

### New component: `InquiryChatResponse.svelte`

**File to create:** `crates/desktop/ui/src/lib/components/investigation/InquiryChatResponse.svelte`

A simple chat-style response renderer:
- Renders markdown text (use `marked` like ResultMessage does)
- Shows inline source citations as clickable links
- Shows a source list at the bottom (like Perplexity)
- Supports streaming state (show cursor animation while `isStreaming` is true)
- Uses the same dark theme CSS variables (`var(--bg-secondary)`, `var(--text-primary)`, etc.)

## SSE Event Schema

| Event | Data | Description |
|---|---|---|
| `inquiry_start` | `{ inquiry_id: string }` | Fast path started |
| `search_results` | `{ count: number, results: InquirySource[] }` | Web search completed |
| `inquiry_chunk` | `{ text: string }` | Streaming text chunk |
| `inquiry_complete` | `{ inquiry_id: string, response: string, sources: InquirySource[] }` | Done |
| `inquiry_error` | `{ message: string }` | Error occurred |

## Performance Target

- Search results: < 2 seconds from query submission
- First text chunk: < 3 seconds from query submission
- Full response: < 8 seconds for typical queries

## Important Notes

- The FAST_MODEL (`minimax/MiniMax-M2.5-highspeed`) is already configured in `engine/src/config.py` as `settings.fast_model`.
- SearXNG is already running in docker-compose as a service. The search tools in `engine/src/orchestrator/tools/` already know how to talk to it.
- The existing `investigation.ts` API and `InlineProgress.svelte` remain untouched -- they are used for full investigations (escalated from inquiry via task 7).
- The `QueryMessage` for inquiries should NOT include `depth` -- depth is an investigation concept. Either make `depth` optional on `QueryMessage` or create a simpler query message variant.

## Acceptance Criteria

1. New `POST /api/v1/inquiry` endpoint in Python engine returns streamed SSE
2. Rust API proxies `/api/inquiry` to the engine endpoint
3. Frontend `streamInquiry()` function correctly parses SSE events
4. Inquiry responses display as chat messages (not investigation progress cards)
5. InlineProgress / organism visualization is NOT shown for inquiry responses
6. Response starts streaming within 3 seconds of query submission
7. Sources are displayed inline and as a list below the response
8. Full investigation pipeline is NOT triggered for inquiry-mode queries
9. Build passes, docker-compose services start correctly
10. The depth selector is not shown for inquiry mode
