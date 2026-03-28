# Task 5: Replace hardcoded colors in App.svelte and shell components

## Goal
Replace every hardcoded color in the app shell — top-level layout, sidebars, modals, login.

## Files to modify
- `crates/desktop/ui/src/App.svelte`
- `crates/desktop/ui/src/lib/components/Sidebar.svelte`
- `crates/desktop/ui/src/lib/components/SettingsModal.svelte`
- `crates/desktop/ui/src/lib/components/LoginModal.svelte`
- `crates/desktop/ui/src/lib/components/AccountDropdown.svelte`
- `crates/desktop/ui/src/lib/components/GraphSyncBanner.svelte`

## Requirements
Same as Task 2 — replace all hardcoded colors with `var(--token)`.

## Special considerations
- App.svelte has the most CSS — be thorough
- SettingsModal should NOT change the theme variable definitions, only its own component styling
- LoginModal is user-facing — ensure it looks polished

## Acceptance criteria
- [ ] Zero hardcoded colors in style blocks across all listed files
- [ ] App shell renders identically to before
