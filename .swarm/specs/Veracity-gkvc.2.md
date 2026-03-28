# Task 2: Replace hardcoded colors in investigation/ components

## Target File

`crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte`
`crates/desktop/ui/src/lib/components/investigation/InquiryChatResponse.svelte`
`crates/desktop/ui/src/lib/components/investigation/InquiryInput.svelte`
`crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte`
`crates/desktop/ui/src/lib/components/investigation/ResultMessage.svelte`
`crates/desktop/ui/src/lib/components/investigation/ClaimsPanel.svelte`
`crates/desktop/ui/src/lib/components/investigation/EvidenceBoard.svelte`
`crates/desktop/ui/src/lib/components/investigation/EvidenceStream.svelte`
`crates/desktop/ui/src/lib/components/investigation/TimelineView.svelte`
`crates/desktop/ui/src/lib/components/investigation/NarrativeMap.svelte`
`crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte`
`crates/desktop/ui/src/lib/components/investigation/LinkToWorkspaceMenu.svelte`

## What To Do

Replace every hardcoded color (`#hex`, `rgb()`, `rgba()`) with the appropriate CSS variable token from the theme system defined in Task 1.

1. **Find every hardcoded color** in `<style>` blocks AND inline `style=` attributes AND SVG `stroke`/`fill` attributes
2. **Map each to the correct semantic token**:
   - Background colors → `var(--bg-*)`
   - Text colors → `var(--text-*)`
   - Border colors → `var(--border-*)` or `var(--glass-border)`
   - Accent highlights → `var(--accent-*)`
   - Semi-transparent overlays → `var(--glass-*)`
   - Scrollbar colors → `var(--scrollbar-*)`
3. **SVG elements**: use `currentColor` where possible (inherits from parent CSS `color`), or `var(--token)` for explicit colors
4. **`color-mix()` is OK** for derived values: `color-mix(in srgb, var(--accent-primary) 20%, transparent)`

### Acceptance criteria

- `grep -P '#[0-9a-fA-F]{3,8}' <file>` returns 0 for each file (in style blocks)
- `grep -P 'rgba?\(' <file>` returns 0 for each file (in style blocks), except inside `color-mix()`
- App renders investigation view identically to before (visual check)

## What NOT To Do

- Do NOT change the visual appearance with the dark theme — the result must look identical to before
- Do NOT introduce new CSS custom properties — only use tokens already defined in the theme system from Task 1
- Do NOT modify component logic, markup structure, or behavior — only change color values
