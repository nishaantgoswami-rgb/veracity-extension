# Task 3: Replace hardcoded colors in focus/ components

## Target File

`crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte`
`crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte`
`crates/desktop/ui/src/lib/components/focus/MatrixView.svelte`
`crates/desktop/ui/src/lib/components/focus/InspectorPanel.svelte`
`crates/desktop/ui/src/lib/components/focus/HypothesisPanel.svelte`
`crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte`
`crates/desktop/ui/src/lib/components/focus/FocusTimelineView.svelte`
`crates/desktop/ui/src/lib/components/focus/InquiryThreadBar.svelte`
`crates/desktop/ui/src/lib/components/focus/EntityProposalModal.svelte`
`crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte`

## What To Do

Replace every hardcoded color (`#hex`, `rgb()`, `rgba()`) with the appropriate CSS variable token from the theme system defined in Task 1. Same mapping rules as Task 2.

1. **Find every hardcoded color** in `<style>` blocks, inline `style=` attributes, and SVG `stroke`/`fill` attributes
2. **Map each to the correct semantic token** (bg, text, border, accent, glass, scrollbar)
3. **KnowledgeGraphCanvas special handling**: Colors passed to the Canvas API JS context must read CSS variables via `getComputedStyle()` — cannot use `var()` in canvas draw calls
4. **LifecycleStatusBadge semantic status colors**: Map active/dormant/concluded states to `var(--accent-success)`, `var(--accent-warning)`, etc.
5. **SVG elements**: use `currentColor` where possible, or `var(--token)` for explicit colors

### Acceptance criteria

- Zero hardcoded colors in style blocks across all listed files
- Canvas rendering still works (KG view)
- Focus views render identically to before

## What NOT To Do

- Do NOT change the visual appearance — the result must look identical to before
- Do NOT introduce new CSS custom properties — only use tokens already defined in the theme system from Task 1
- Do NOT modify component logic, markup structure, or behavior — only change color values
- Do NOT use `var()` directly in Canvas API draw calls — use `getComputedStyle()` to read variable values into JS
