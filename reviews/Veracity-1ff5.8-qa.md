### Status: PASS

## Summary
All spec requirements met. No new type errors introduced.

## Spec Checklist

1. **`ErrorMessage` interface updated** — `query?: string` field added to `inquiry.ts:59` ✅
2. **`runInvestigation` onError** — passes `query` to error message (line 229) ✅
3. **`runInvestigation` catch block** — passes `query` to error message (line 255) ✅
4. **`runInquiry` onError** — passes `query` to error message (line 330) ✅
5. **`runInquiry` catch block** — passes `query` to error message (line 346) ✅
6. **`handleRetry()` updated** — uses `errorMsg.query` when available; falls back to last query message for investigation retries (lines 394-418) ✅

## What NOT To Do — Verified

- No auto-retry or reconnection logic added ✅
- SSE streaming code not modified ✅
- `ErrorMessage.svelte` component not modified ✅

## Type Check

`svelte-check` reports 56 errors/53 warnings — identical to `main` branch baseline. No regressions introduced by this branch.

## Notes

The `handleRetry()` implementation uses `[...messages].reverse().find()` instead of `findLast()` (spec's suggestion) — functionally equivalent. It also adds a fallback path for investigation retries (with depth), which is additive and not prohibited by the spec.
