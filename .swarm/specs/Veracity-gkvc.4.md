# Task 4: Replace hardcoded colors in workspace/ and top-level components

## Goal
Replace every hardcoded color with CSS variable tokens in workspace/ directory and workspace-related top-level components.

## Files to modify
- `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`
- `crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte`
- `crates/desktop/ui/src/lib/components/workspace/ActivityFeed.svelte`
- `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`
- `crates/desktop/ui/src/lib/components/InvestigationProgress.svelte`
- `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte`
- `crates/desktop/ui/src/lib/components/WorkspaceLibrary.svelte`
- `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte`

## Requirements
Same as Task 2 — replace all hardcoded colors with `var(--token)`.

## Acceptance criteria
- [ ] Zero hardcoded colors in style blocks across all listed files
- [ ] Workspace views render identically to before
