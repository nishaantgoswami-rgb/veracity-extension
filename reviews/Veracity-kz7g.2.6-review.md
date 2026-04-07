# Review: Veracity-kz7g.2.6 — Wire shared frontend to canonical workspace contract

### Status: NEEDS_CHANGES

---

### Issue 1 (highest priority)
File: `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte:505-557`
Problem: Dead code block for the `notes` tab remains in the template. While `activeTab` is correctly typed as `'summary' | 'analysis' | 'sources' | 'evidence'` (line 22), the template still contains a full `{:else if activeTab === 'notes'}` block that renders the notes tab UI. This violates the spec requirement: "Do not keep Notes as a top-level canonical workspace tab."
Fix: Delete lines 505–557 entirely (the `notes` tab conditional block and all its content).

---

### Issue 2
File: `crates/desktop/ui/src/lib/components/WorkspaceLibrary.svelte:100-103`
Problem: `createWorkspace` passes `newWorkspaceTemplate` as both the `template` AND `workspace_type` parameter:

```typescript
const newWorkspace = await apiCreateWorkspace(
  newWorkspaceName.trim(),
  newWorkspaceDescription.trim() || null,
  newWorkspaceTemplate || null,   // ← template
  newWorkspaceTemplate || null,   // ← workspace_type (SAME VALUE)
);
```

Per the `Workspace` type in `types.ts`, `template` is `string | null` and `workspace_type` is `string` (required). These are semantically distinct canonical fields. Passing the same value for both means `workspace_type` is always identical to `template`, which defeats the purpose of the canonical Block 2 contract that distinguishes them.
Fix: The template picker UI should provide or derive a `workspace_type` value distinct from `template`. At minimum, default `workspace_type` to a canonical value (e.g., `'casefile'`) or map the selected template to the appropriate workspace type.

---

### Summary

The core workspace tabs (`Summary`, `Analysis`, `Sources`, `Evidence`) are correctly implemented and backed by the canonical `WorkspaceDetail` payload. Monitoring controls are properly placed in the header, not as a tab. The `engine_status` field is displayed in the header stats. The promotion entry point in `ResearchWorkspace.svelte` correctly uses the full `PromoteWorkspaceRequest` canonical contract.

Two issues prevent a PASS:
1. **Dead `notes` tab block** in the template must be removed.
2. **Template/workspace_type collision** in `WorkspaceLibrary.svelte` — the same value is passed for two semantically distinct canonical fields.
