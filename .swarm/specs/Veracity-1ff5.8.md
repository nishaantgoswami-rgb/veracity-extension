# Fix network error recovery

## Target File

`crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

## What To Do

1. Find the `handleRetry()` function (around lines 390-405). It removes messages after the last query and re-runs.

2. The problem: when a network error occurs, the user's original query text is lost. The error message component shows the error but the input field is empty.

3. Find where error messages are created — look for where `inquiryStore.addMessage` is called with `kind: 'error'`. The error message should carry the original query text.

4. In the error handling code (in `runInquiry` or `runInvestigation` catch blocks), preserve the query in the error message:
```typescript
inquiryStore.addMessage(inquiryId, {
  kind: 'error',
  id: 'err_' + Date.now(),
  message: error.message || 'Stream error: network error',
  ts: Date.now(),
  query: lastQuery, // ADD THIS — preserve the original query
});
```

5. Check the ErrorMsg type in `crates/desktop/ui/src/lib/types/inquiry.ts`. If it doesn't have a `query` field, add one as optional:
```typescript
export interface ErrorMsg {
  kind: 'error';
  id: string;
  message: string;
  ts: number;
  query?: string; // preserved for retry
}
```

6. In `handleRetry()`, use the preserved query from the error message instead of searching for the last query message:
```typescript
function handleRetry() {
  // Find the error message that has the query
  const errorMsg = activeInquiry?.messages.findLast(m => m.kind === 'error' && m.query);
  if (errorMsg?.query) {
    // Remove error and re-run with preserved query
    inquiryStore.removeMessagesAfter(selectedId, errorMsg.id);
    runInquiry(selectedId, errorMsg.query);
  }
}
```

## What NOT To Do

- Do NOT add auto-retry or reconnection logic — just preserve the query
- Do NOT modify the SSE streaming code
- Do NOT change the ErrorMessage.svelte component display

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
