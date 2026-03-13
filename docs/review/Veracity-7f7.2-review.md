## Review: Investigation Shell UI (Veracity-7f7.2)
### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: crates/desktop/ui/src/lib/components/InvestigationProgress.svelte:14
Problem: When investigation completes, `currentPhase` is set to 'complete', but the phases array only includes ['decompose', 'search', 'extract', 'analyze', 'synthesize']. Since 'complete' is not in the array, indexOf returns -1, causing ALL phases to show as 'pending' instead of 'done'.
Fix: Add 'complete' to the phases array, e.g., `{ id: 'complete', label: 'Complete' }`, or handle the 'complete' case specially in phaseStatus() to mark all phases as done.

### Issue 2 (medium priority)
File: crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte:53
Problem: The onToolCall callback is called with only one argument (`onToolCall(tool)`) but the API definition expects two parameters: `(tool: string, input: Record<string, unknown>)`. While this works at runtime (extra args are ignored), it's a type mismatch.
Fix: Either update the component to accept both parameters, or update the API type to make the second parameter optional: `onToolCall?: (tool: string, input?: Record<string, unknown>) => void;`

### Issue 3 (low priority)
File: crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte (App.svelte change)
Problem: The spec mentions modifying SearchPage.svelte (or equivalent parent), but instead ResearchWorkspace is still imported in App.svelte even though it's not used in this change.
Fix: Remove the unused `import ResearchWorkspace` from App.svelte to keep the codebase clean.
