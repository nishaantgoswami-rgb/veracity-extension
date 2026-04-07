### Status: NEEDS_CHANGES

### Issue 1 (highest priority — runtime bug)
File: `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte:4` and `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte:374-409`

Problem: The local function `promoteToWorkspace` on line 374 shadows the imported `promoteToWorkspace` from `../api` (line 4). When the local function calls `promoteToWorkspace(request)` on line 409, it calls itself recursively instead of the imported API function. This will cause a stack overflow or silent failure at runtime.

Fix: Rename the local function to avoid shadowing, e.g.:
```typescript
// Line 4: keep the import
import { deepResearch, streamResearchQuerySSE, getWorkspaceGraph, promoteToWorkspace as apiPromoteToWorkspace, type ResearchSource } from '../api';

// Lines 374–418: rename local function
async function handlePromoteToWorkspace() {
  // ... existing logic ...
  const response = await apiPromoteToWorkspace(request);  // line 409
  // ...
}
```

### Issue 2 (medium priority)
File: `crates/desktop/ui/src/lib/components/WorkspaceLibrary.svelte:97–102`

Problem: In `createWorkspace()`, both the `template` and `workspaceType` arguments are passed the same value `newWorkspaceTemplate || null`. Per the canonical contract, these are distinct fields (`template` is the workspace template type like "casefile", "investigation"; `workspace_type` is the canonical Block 2 type). Passing the same value means `workspace_type` will be set to a template value like "casefile" instead of the intended type.

Fix:
```typescript
const newWorkspace = await apiCreateWorkspace(
  newWorkspaceName.trim(),
  newWorkspaceDescription.trim() || null,
  newWorkspaceTemplate || null,       // template
  newWorkspaceTemplate || 'casefile', // workspace_type (default to 'casefile' if empty)
);
```
Or map `newWorkspaceTemplate` to an appropriate `workspace_type` value based on the template selected.

### Summary

The core refactor — four canonical tabs (Summary, Analysis, Sources, Evidence), canonical `WorkspaceDetail` consumption, monitor controls moved out of tabs, `engine_status` displayed in header, notes shown as Analysis sub-section — is correctly implemented in `WorkspaceDetail.svelte`. Types in `types.ts` align with the canonical contract. Transport implementations pass `workspace_type` correctly.

However, the critical shadowing bug in `ResearchWorkspace.svelte` makes the promote-to-workspace action fail at runtime, and `WorkspaceLibrary.svelte` passes duplicate values for `template`/`workspace_type`. These must be fixed before merging.
