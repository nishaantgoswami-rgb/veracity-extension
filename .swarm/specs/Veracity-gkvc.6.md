# Task 6: Replace hardcoded colors in remaining feature components

## Target File

`crates/desktop/ui/src/lib/components/ArticleList.svelte`
`crates/desktop/ui/src/lib/components/ArticleDetail.svelte`
`crates/desktop/ui/src/lib/components/EvidencePanel.svelte`
`crates/desktop/ui/src/lib/components/ExportsView.svelte`
`crates/desktop/ui/src/lib/components/FeedDiscovery.svelte`
`crates/desktop/ui/src/lib/components/ModeAnswer.svelte`
`crates/desktop/ui/src/lib/components/MonitorPage.svelte`
`crates/desktop/ui/src/lib/components/NarrativeSidebar.svelte`
`crates/desktop/ui/src/lib/components/SearchPage.svelte`
`crates/desktop/ui/src/lib/components/TheoryManager.svelte`

## What To Do

Replace every hardcoded color (`#hex`, `rgb()`, `rgba()`) with the appropriate CSS variable token from the theme system defined in Task 1. Same mapping rules as Task 2.

1. **Find every hardcoded color** in `<style>` blocks, inline `style=` attributes, and SVG `stroke`/`fill` attributes
2. **Map each to the correct semantic token** (bg, text, border, accent, glass, scrollbar)
3. **SVG elements**: use `currentColor` where possible, or `var(--token)` for explicit colors
4. **`color-mix()` is OK** for derived values

### Acceptance criteria

- Zero hardcoded colors in style blocks across all listed files
- All feature views render identically to before

## What NOT To Do

- Do NOT change the visual appearance — the result must look identical to before
- Do NOT introduce new CSS custom properties — only use tokens already defined in the theme system from Task 1
- Do NOT modify component logic, markup structure, or behavior — only change color values
