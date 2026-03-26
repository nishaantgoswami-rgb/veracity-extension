### Status: PASS

## Summary
Escalation implementation complete.

### Changes Made
1. **ResearchWorkspaceView.svelte** — Complete rewrite from old claims/sources workspace to Scholar's Desk layout with KnowledgeGraphCanvas, InspectorPanel, InquiryThreadBar, and drawer-based InquiryView
2. **InvestigationWorkspace.svelte** — Updated prop from `workspaceId` to `focusId`
3. **api/focus.ts** — Populated with fetch functions for focus data, KG nodes, KG edges, and linked inquiries (was empty stub)

### Verification
- No `workspaceStore` imports remain in ResearchWorkspaceView
- All three focus components (KnowledgeGraphCanvas, InspectorPanel, InquiryThreadBar) imported and wired
- InvestigationWorkspace passes `focusId` prop
- Rust workspace compiles clean (excluding pre-existing Tauri dist issue)
- Docker compose config valid
