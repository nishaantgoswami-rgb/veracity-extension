## Status: PASS

### Acceptance Criteria
- [x] Criterion 1 — met: "Research this" button appears below inquiry chat responses (not during streaming) - implemented via `showEscalation = $derived(!message.isStreaming && message.text.length > 0)` in InquiryChatResponse.svelte
- [x] Criterion 2 — met: "Investigate this" button appears below inquiry chat responses - same logic as above
- [x] Criterion 3 — met: Clicking "Research this" creates a Research workspace, links the inquiry, navigates to workspace view - implemented in `handleResearchThis()` in InquiryView.svelte calling `escalateToResearch()`
- [x] Criterion 4 — met: Clicking "Investigate this" creates an Investigation workspace, links the inquiry, starts engine, navigates to workspace view - implemented in `handleInvestigateThis()` in InquiryView.svelte calling `escalateToInvestigation()`. Engine start calls `startInvestigation()` API.
- [x] Criterion 5 — met: Inquiry's `workspaceId` is set after escalation - via `inquiryStore.setWorkspaceId(inquiryId, workspaceId)` in escalate.ts
- [x] Criterion 6 — met: Workspace's `inquiryIds` includes the source inquiry - handled in `createWorkspace()` with `initialInquiryId` parameter
- [x] Criterion 7 — met: Initial research pipeline runs automatically on new Research workspace - `escalateToResearch()` calls `runInitialResearchPipeline()` which invokes `streamResearchQuerySSE` and updates the workspace knowledge graph with claims
- [x] Criterion 8 — met: Researcher Engine starts automatically on new Investigation workspace - `escalateToInvestigation()` calls `startInvestigation()` API and updates workspace engine status
- [x] Criterion 9 — met: If inquiry is already linked to a workspace, show "View workspace" instead of escalation buttons - implemented via `linkedWorkspace` derived state and conditional rendering with `onViewWorkspace` prop
- [x] Criterion 10 — met: "Link to workspace" dropdown shows existing workspaces and creates bidirectional link - LinkToWorkspaceMenu.svelte created with proper styling and `linkInquiryToWorkspace()` action
- [x] Criterion 11 — met: Navigation between inquiry and workspace views works smoothly via sidebar - InvestigationWorkspace.svelte wires `onNavigate` handler that updates `selectedId` and `selectedType`, routing correctly
- [x] Criterion 12 — met: Build passes - frontend builds successfully (`npm run build` completes in 2.22s), API compiles successfully (`cargo check -p veracity-api`)

### Issues Found

1. **Minor: Duplicate $effect in InquiryView.svelte** (non-blocking)

   There are two identical `$effect` blocks handling auto-scroll in InquiryView.svelte (lines 28-35 and 71-78). Both run the same scroll logic when `inquiry.messages.length` changes. This is a copy-paste error introduced when inserting the escalation handlers. The duplicate is harmless (scroll runs twice) but should be cleaned up.

   **Fix**: Remove the second `$effect` block (lines 71-78) in InquiryView.svelte:

   ```svelte
   // DELETE THIS BLOCK (lines 71-78):
   $effect(() => {
     const _len = inquiry.messages.length;
     tick().then(() => {
       if (scrollContainer) {
         scrollContainer.scrollTo({ top: scrollContainer.scrollHeight, behavior: 'smooth' });
       }
     });
   });
   ```

### Build Check
- Frontend: **PASS** - `npm run build` completes in 2.22s with only pre-existing a11y warnings
- Engine: **N/A** - No Python engine changes in this task
- API: **PASS** - `cargo check -p veracity-api` compiles successfully

### Summary

All 12 acceptance criteria are met. The implementation correctly:
- Shows escalation buttons only after streaming completes
- Prevents double-click with `isEscalating` flag
- Creates workspaces and establishes bidirectional links
- Triggers research pipeline via `streamResearchQuerySSE` 
- Triggers researcher engine via `startInvestigation`
- Shows "View workspace" for already-linked inquiries
- Navigation works correctly between inquiry and workspace views

The only issue is the duplicate `$effect` which is a minor code quality concern that doesn't affect functionality. The implementation is ready for merge with this as a follow-up cleanup item.
