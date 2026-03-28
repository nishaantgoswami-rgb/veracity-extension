# Inquiry API: background task + history endpoints

## Bead: Veracity-tmgh.5

## Description

Modify engine/src/api/inquiry.py: wrap run_inquiry() in asyncio.create_task so it completes even if client disconnects (use Queue pattern from investigation API). Add GET /inquiries, GET /inquiries/{id}, DELETE /inquiries/{id} endpoints. All scoped by X-User-Id header.

## Files

- `engine/src/api/inquiry.py` — MODIFY: background task pattern + new endpoints

## Details

### Background task pattern

Currently the inquiry endpoint directly streams the async generator. Change to:

1. Create an `asyncio.Queue`
2. Spawn `asyncio.create_task(_run())` that consumes the generator, puts events on the queue, and persists to DB
3. Stream from the queue to the client

```python
@router.post("/inquiry")
async def inquiry_endpoint(body: InquiryRequest, x_user_id: str = Header(default="anonymous")):
    inquiry_id = f"inq_{int(time.time())}_{uuid.uuid4().hex[:6]}"
    queue: asyncio.Queue[str | None] = asyncio.Queue()

    async def _run():
        try:
            async for event in run_inquiry(
                query=body.query, language=body.language,
                user_id=x_user_id, inquiry_id=inquiry_id,
                repo=_get_inquiry_repo(),
            ):
                await queue.put(event)
        except Exception as e:
            logger.error("Inquiry background task failed: %s", e)
        finally:
            await queue.put(None)  # sentinel

    asyncio.create_task(_run())

    async def _stream():
        while True:
            event = await queue.get()
            if event is None:
                break
            yield event

    return StreamingResponse(_stream(), media_type="text/event-stream")
```

**The `_get_inquiry_repo()` helper** should return the InquiryRepository from a module-level variable set during lifespan init (same pattern as `store` in `engine/src/api/__init__.py`).

### New endpoints

```python
@router.get("/inquiries")
async def list_inquiries(x_user_id: str = Header(default="anonymous"),
                         limit: int = 30, offset: int = 0):
    repo = _get_inquiry_repo()
    if repo is None:
        return []
    return await repo.list_inquiries(x_user_id, limit, offset)

@router.get("/inquiries/{inquiry_id}")
async def get_inquiry(inquiry_id: str, x_user_id: str = Header(default="anonymous")):
    repo = _get_inquiry_repo()
    if repo is None:
        raise HTTPException(404, "Persistence not configured")
    inquiry = await repo.get_inquiry(inquiry_id, x_user_id)
    if not inquiry:
        raise HTTPException(404, "Inquiry not found")
    messages = await repo.get_messages(inquiry_id, x_user_id)
    return {**inquiry, "messages": messages}

@router.delete("/inquiries/{inquiry_id}")
async def delete_inquiry(inquiry_id: str, x_user_id: str = Header(default="anonymous")):
    repo = _get_inquiry_repo()
    if repo is None:
        raise HTTPException(404, "Persistence not configured")
    deleted = await repo.delete_inquiry(inquiry_id, x_user_id)
    if not deleted:
        raise HTTPException(404, "Inquiry not found")
    return {"status": "deleted"}
```

### Module-level repo holder

```python
# Set by main.py lifespan
inquiry_repo: InquiryRepository | None = None

def _get_inquiry_repo() -> InquiryRepository | None:
    return inquiry_repo
```

## Reference

See `engine/src/api/__init__.py` for the existing asyncio.create_task pattern used by investigations.
See `engine/src/api/inquiry.py` for the current inquiry endpoint.
