# Task 3: Replace hardcoded colors in focus/ components

## Goal
Replace every hardcoded color with CSS variable tokens in focus/ directory components.

## Files to modify
- `crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte`
- `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte`
- `crates/desktop/ui/src/lib/components/focus/MatrixView.svelte`
- `crates/desktop/ui/src/lib/components/focus/InspectorPanel.svelte`
- `crates/desktop/ui/src/lib/components/focus/HypothesisPanel.svelte`
- `crates/desktop/ui/src/lib/components/focus/ActivityFeed.svelte`
- `crates/desktop/ui/src/lib/components/focus/FocusTimelineView.svelte`
- `crates/desktop/ui/src/lib/components/focus/InquiryThreadBar.svelte`
- `crates/desktop/ui/src/lib/components/focus/EntityProposalModal.svelte`
- `crates/desktop/ui/src/lib/components/focus/LifecycleStatusBadge.svelte`

## Requirements
Same as Task 2 — replace all hardcoded `#hex`, `rgb()`, `rgba()` with `var(--token)`.

## Special considerations
- KnowledgeGraphCanvas uses Canvas API — colors passed to JS context need to read CSS variables via `getComputedStyle()`
- LifecycleStatusBadge has semantic status colors (active/dormant/concluded) — use `var(--accent-success)`, `var(--accent-warning)`, etc.

## Acceptance criteria
- [ ] Zero hardcoded colors in style blocks across all listed files
- [ ] Canvas rendering still works (KG view)
- [ ] Focus views render identically to before
