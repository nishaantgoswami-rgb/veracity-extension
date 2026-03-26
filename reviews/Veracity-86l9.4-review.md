### Status: PASS

### Summary
The implementation matches the spec exactly. `ResearchWorkspaceView.svelte` was completely rewritten with the Scholar's Desk layout, wiring together KnowledgeGraphCanvas, InspectorPanel, and InquiryThreadBar with shared selection state. The parent component `InvestigationWorkspace.svelte` was updated to pass `focusId` instead of `workspaceId`. All reference files exist and imports are correct.

### Verification Checklist
- ✅ `ResearchWorkspaceView.svelte` completely rewritten per spec
- ✅ Prop changed from `workspaceId: string` to `focusId: string`
- ✅ `InvestigationWorkspace.svelte` updated: `<ResearchWorkspaceView focusId={selectedId} />`
- ✅ All required imports present: KnowledgeGraphCanvas, InspectorPanel, InquiryThreadBar, InquiryView, inquiryStore
- ✅ No `workspaceStore` import (correctly removed)
- ✅ All reference files exist (focus.ts types, api/focus.ts, inquiries.svelte.ts store, InquiryView.svelte)
- ✅ Type signatures match: `handleSelectNode` accepts `string | null` matching KnowledgeGraphCanvas's `onSelectNode` prop
- ✅ `linkedInquiries` type `{ id, title, nodeCount }` passed to InspectorPanel which expects `{ id, title }` — TypeScript structural typing allows extra fields
- ✅ Empty callback handlers `() => {}` passed to InquiryView as specified (callbacks are optional/stubbed in this phase)

### Minor Note (Non-blocking)
The Rust `cargo check --workspace` fails with:
```
error: The `frontendDist` configuration is set to `"ui/dist"` but this path doesn't exist
```
This is a Tauri build setup issue (missing frontend build artifact), not related to this code change. The Rust/TypeScript code itself is correct.
