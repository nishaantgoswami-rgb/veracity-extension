# Review: Veracity-86l9.7 — Fix escalation to use Focus API + update Sidebar

### Status: PASS

### Summary

All three target files have been correctly updated to use the Focus API instead of the local workspace store. The implementation follows the spec exactly:

1. **escalate.ts** — Now uses `focusStore` for all Focus operations. Uses `focusStore.createFocus()`, `focusStore.linkInquiry()`, and `focusStore.unlinkInquiry()`. Preserves `inquiryStore.setWorkspaceId()` for backward-compatible `workspaceId` field usage.

2. **Sidebar.svelte** — Uses `focusStore.focuses` instead of `workspaceStore`. Correctly filters by `focus.type === 'research'` and `focus.type === 'investigation'`. Updated linked badge to use `getFocusType()` and `focus.engine_status` for investigation status indicators.

3. **InvestigationWorkspace.svelte** — Added `focusStore` import and initialization via `focusStore.loadFromServer()` in `onMount`. Passes `focusId={selectedId}` to `ResearchWorkspaceView`.

### Verification Results

```
✓ escalate.ts uses focusStore, no workspaceStore
✓ Sidebar.svelte uses focusStore, no workspaceStore  
✓ InvestigationWorkspace.svelte passes focusId prop
✓ InvestigationWorkspace.svelte loads focusStore on mount
```

### Notes

- The Rust cargo check failed due to missing `ui/dist` frontend build artifact, but this is unrelated to the TypeScript changes and is a build environment issue.
- All exported functions from `escalate.ts` are present: `escalateToResearch`, `escalateToInvestigation`, `linkInquiryToFocus`, `unlinkInquiry`, `isInquiryLinked`, `getLinkedFocus`.
- The `engine_status` field usage in Sidebar matches the `Focus` interface definition in `focuses.svelte.ts`.
