## Status: NEEDS_CHANGES

### Acceptance Criteria

- [x] Criterion 1 — met: "Research this" button appears below inquiry chat responses (not during streaming) - implemented via `showEscalation = $derived(!message.isStreaming && message.text.length > 0)` in InquiryChatResponse.svelte
- [x] Criterion 2 — met: "Investigate this" button appears below inquiry chat responses - same logic as above
- [x] Criterion 3 — met: Clicking "Research this" creates a Research workspace, links the inquiry, navigates to workspace view - implemented in `handleResearchThis()` in InquiryView.svelte calling `escalateToResearch()`
- [x] Criterion 4 — met: Clicking "Investigate this" creates an Investigation workspace, links the inquiry, starts engine, navigates to workspace view - implemented in `handleInvestigateThis()` in InquiryView.svelte calling `escalateToInvestigation()`. Engine start is marked as TODO.
- [x] Criterion 5 — met: Inquiry's `workspaceId` is set after escalation - via `inquiryStore.setWorkspaceId(inquiryId, workspaceId)` in escalate.ts
- [x] Criterion 6 — met: Workspace's `inquiryIds` includes the source inquiry - handled in `createWorkspace()` with `initialInquiryId` parameter
- [ ] Criterion 7 — PARTIALLY met: Initial research pipeline should run automatically on new Research workspace, but the actual call to `streamResearch` is commented out as TODO in escalate.ts (lines 60-77). Placeholder comment exists but no actual integration.
- [ ] Criterion 8 — PARTIALLY met: Researcher Engine should start automatically on new Investigation workspace, but the actual call to `startEngine` is commented out as TODO in escalate.ts (lines 96-109). Placeholder comment exists but no actual API integration exists.
- [x] Criterion 9 — met: If inquiry is already linked to a workspace, show "View workspace" instead of escalation buttons - implemented via `linkedWorkspace` derived state and conditional rendering
- [x] Criterion 10 — met: "Link to workspace" dropdown shows existing workspaces and creates bidirectional link - LinkToWorkspaceMenu.svelte created with proper styling
- [x] Criterion 11 — met: Navigation between inquiry and workspace views works smoothly via sidebar - InvestigationWorkspace.svelte wires `onNavigate` handler that updates `selectedId` and `selectedType`
- [x] Criterion 12 — met: Build passes - frontend builds successfully (`npm run build` completes)

### Issues Found

1. **Criteria 7 & 8 - Research pipeline and engine not started**: The `escalateToResearch()` and `escalateToInvestigation()` functions have TODO comments where the actual research pipeline and engine start should be called. The imports for `streamResearch` and `startEngine` from `'../api/research'` and `'../api/researcher-engine'` don't exist.

   **Fix**: Either:
   - Implement the actual API calls to start the research pipeline and engine (requires tasks 5 and 6 integration), OR
   - If tasks 5/6 aren't available, the acceptance criteria should be updated to reflect that these are "placeholder" rather than "met"

2. **Missing API functions**: The spec references importing from `'../api/research'` and `'../api/researcher-engine'` but these modules don't exist with those exports. There's `streamResearchQuerySSE` in `api.ts` but no `streamResearch` function.

   **Fix**: Either create the missing API modules/functions or update the spec to use existing function names.

### Build Check

- Frontend: **PASS** - `npm run build` completes successfully with only a11y warnings
- Engine: **N/A** - Python engine not applicable to this task
- API: **PASS** - `cargo check -p veracity-api` compiles successfully

### Summary

The core UX flow is implemented correctly:
- Escalation buttons appear in the right place (not during streaming)
- Workspaces are created and linked bidirectionally
- Navigation works between inquiry and workspace views
- Double-click prevention is implemented
- "View workspace" button shows when already linked
- LinkToWorkspaceMenu component exists
- Sidebar shows linked badges and investigation status

However, criteria 7 and 8 are not actually implemented - they are TODO placeholders. The implementation should be marked as NEEDS_CHANGES until the research pipeline (task 5) and researcher engine (task 6) integration is complete, OR the acceptance criteria should be updated to reflect that these are deferred.
