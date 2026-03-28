# Task 4: Replace hardcoded colors in workspace/ and top-level components

## Target File

`crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`
`crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte`
`crates/desktop/ui/src/lib/components/workspace/ActivityFeed.svelte`
`crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`
`crates/desktop/ui/src/lib/components/InvestigationProgress.svelte`
`crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte`
`crates/desktop/ui/src/lib/components/WorkspaceLibrary.svelte`
`crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte`

## What To Do

Replace every hardcoded color (`#hex`, `rgb()`, `rgba()`) with the appropriate CSS variable token from the theme system defined in Task 1. Same mapping rules as Task 2.

1. **Find every hardcoded color** in `<style>` blocks, inline `style=` attributes, and SVG `stroke`/`fill` attributes
2. **Map each to the correct semantic token** (bg, text, border, accent, glass, scrollbar)
3. **SVG elements**: use `currentColor` where possible, or `var(--token)` for explicit colors
4. **`color-mix()` is OK** for derived values

### Acceptance criteria

- Zero hardcoded colors in style blocks across all listed files
- Workspace views render identically to before

## What NOT To Do

- Do NOT change the visual appearance — the result must look identical to before
- Do NOT introduce new CSS custom properties — only use tokens already defined in the theme system from Task 1
- Do NOT modify component logic, markup structure, or behavior — only change color values
