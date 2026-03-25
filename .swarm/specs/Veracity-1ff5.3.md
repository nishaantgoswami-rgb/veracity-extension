# Wire investigation results through ResultMessage

## Target File

`crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

## What To Do

Investigation results already render correctly when they arrive as `kind: 'result'` messages in the inquiry message list. The `InquiryView.svelte` message loop at line 166 renders `ResultMessage` for `msg.kind === 'result'`.

The issue is in how `onComplete()` transforms and stores the result. Check the `onComplete` callback (around line 199-210) that handles the investigation complete event.

1. Read `InvestigationWorkspace.svelte` and find the `onComplete` callback.

2. Verify it creates a message with `kind: 'result'` and a properly structured payload that `ResultMessage.svelte` expects. The ResultMessage component at `crates/desktop/ui/src/lib/components/investigation/ResultMessage.svelte` expects a message of type `ResultMsg` from `crates/desktop/ui/src/lib/types/inquiry.ts`.

3. Read the `ResultMsg` type definition in `crates/desktop/ui/src/lib/types/inquiry.ts` to see what fields it expects.

4. Read `ResultMessage.svelte` to see what fields it renders (claims, sources, narratives, timeline sections via accordion).

5. Read the `transformResult` utility at `crates/desktop/ui/src/lib/utils/transformResult.ts` — the onComplete callback likely uses this.

6. Verify the transform output matches the `ResultMsg` type. If there's a mismatch (e.g., missing fields, wrong field names), fix the transform or the onComplete callback so the result message has all required fields.

7. If investigation results ARE already rendering as ResultMessage but the sections are empty (claims=[], sources=[], etc.), the issue is in the backend response format. Check `crates/desktop/ui/src/lib/types/investigation.ts` for the `InvestigationResult` type and verify the backend SSE `complete` event payload matches.

8. If ResultMessage shows empty sections with no message, add empty state text:
   - In `ResultMessage.svelte`, find each section (claims, sources, narratives, timeline)
   - Where it checks `result.claims.length === 0` or similar, render a message like:
   ```svelte
   {:else}
     <p class="empty-state">No claims extracted from this investigation.</p>
   ```

## What NOT To Do

- Do NOT rewrite ResultMessage.svelte from scratch
- Do NOT change the investigation SSE event format
- Do NOT modify the investigation backend
- Do NOT change how InquiryView renders the message loop

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
