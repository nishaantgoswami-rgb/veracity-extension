# Hybrid frontend inquiry store

## Bead: Veracity-tmgh.10

## Description

Modify crates/desktop/ui/src/lib/stores/inquiries.svelte.ts to load from API on init (async loadFromServer), keep localStorage as cache/fallback. On createInquiry/deleteInquiry fire API calls. Server is source of truth when available.

## Files

- `crates/desktop/ui/src/lib/stores/inquiries.svelte.ts` — MODIFY: hybrid local+remote

## Details

### Changes

1. **Add async `loadFromServer()` method** that fetches inquiry history from API and replaces local state:

```typescript
async loadFromServer() {
  try {
    const serverInquiries = await fetchInquiryHistory();
    if (serverInquiries.length > 0) {
      this.inquiries = serverInquiries;
      persistToStorage(this.inquiries);
    }
    this._loaded = true;
  } catch {
    // Fall back to localStorage (offline mode or no persistence)
    this._loaded = true;
  }
}
```

2. **Add `_loaded` state** to track whether server data has been fetched.

3. **On `deleteInquiry()`** — also fire API call (fire-and-forget):

```typescript
deleteInquiry(inquiryId: string) {
  this.mutate(inquiries => inquiries.filter(t => t.id !== inquiryId));
  // Fire-and-forget server delete
  deleteInquiryRemote(inquiryId).catch(() => {});
}
```

4. **Keep localStorage as cache** — the `persistToStorage()` call stays in `mutate()`. This ensures the app works offline or before server data loads.

5. **Do NOT change the real-time flow** — when an inquiry is actively streaming via SSE, messages are still added via `addMessage()` to local state. The server persists them independently via the background task.

### Import

```typescript
import { fetchInquiryHistory, deleteInquiryRemote } from '../api/inquiry';
```

### When to call loadFromServer()

The `loadFromServer()` should be called once when the app initializes. The caller (likely the root layout or InvestigationWorkspace component) should call it:

```typescript
import { inquiryStore } from '../stores/inquiries.svelte';
// On mount:
inquiryStore.loadFromServer();
```

**CRITICAL**: Do NOT make the constructor async. Keep localStorage loading synchronous in the constructor for instant UI. The server load is an async overlay that replaces data when ready.

## Reference

See `crates/desktop/ui/src/lib/stores/inquiries.svelte.ts` for current implementation.
See `crates/desktop/ui/src/lib/api/inquiry.ts` for API functions.
