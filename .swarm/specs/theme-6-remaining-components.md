# Task 6: Replace hardcoded colors in remaining feature components

## Goal
Replace every hardcoded color in the remaining feature components not covered by Tasks 2-5.

## Files to modify
- `crates/desktop/ui/src/lib/components/ArticleList.svelte`
- `crates/desktop/ui/src/lib/components/ArticleDetail.svelte`
- `crates/desktop/ui/src/lib/components/EvidencePanel.svelte`
- `crates/desktop/ui/src/lib/components/ExportsView.svelte`
- `crates/desktop/ui/src/lib/components/FeedDiscovery.svelte`
- `crates/desktop/ui/src/lib/components/ModeAnswer.svelte`
- `crates/desktop/ui/src/lib/components/MonitorPage.svelte`
- `crates/desktop/ui/src/lib/components/NarrativeSidebar.svelte`
- `crates/desktop/ui/src/lib/components/SearchPage.svelte`
- `crates/desktop/ui/src/lib/components/TheoryManager.svelte`

## Requirements
Same as Task 2 — replace all hardcoded colors with `var(--token)`.

## Acceptance criteria
- [ ] Zero hardcoded colors in style blocks across all listed files
- [ ] All feature views render identically to before
