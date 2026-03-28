# Task 5: Replace hardcoded colors in App.svelte and shell components

## Target File

`crates/desktop/ui/src/App.svelte`
`crates/desktop/ui/src/lib/components/Sidebar.svelte`
`crates/desktop/ui/src/lib/components/SettingsModal.svelte`
`crates/desktop/ui/src/lib/components/LoginModal.svelte`
`crates/desktop/ui/src/lib/components/AccountDropdown.svelte`
`crates/desktop/ui/src/lib/components/GraphSyncBanner.svelte`

## What To Do

Replace every hardcoded color (`#hex`, `rgb()`, `rgba()`) in the app shell with CSS variable tokens from the theme system defined in Task 1. Same mapping rules as Task 2.

1. **Find every hardcoded color** in `<style>` blocks, inline `style=` attributes, and SVG `stroke`/`fill` attributes
2. **Map each to the correct semantic token** (bg, text, border, accent, glass, scrollbar)
3. **App.svelte has the most CSS** — be thorough and systematic
4. **LoginModal is user-facing** — ensure it looks polished after token replacement
5. **SVG elements**: use `currentColor` where possible, or `var(--token)` for explicit colors

### Acceptance criteria

- Zero hardcoded colors in style blocks across all listed files
- App shell renders identically to before

## What NOT To Do

- Do NOT change the visual appearance — the result must look identical to before
- Do NOT introduce new CSS custom properties — only use tokens already defined in the theme system from Task 1
- Do NOT modify component logic, markup structure, or behavior — only change color values
- Do NOT change the theme variable definitions in SettingsModal — only change its own component styling
