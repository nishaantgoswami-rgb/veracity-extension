# Task 7: Wire up theme switching in Settings

## Target File

`crates/desktop/ui/src/lib/components/SettingsModal.svelte`
`crates/desktop/ui/src/App.svelte`

## What To Do

Make the Theme dropdown in SettingsModal functional — switching between dark and light themes.

1. **SettingsModal**: Replace the disabled "Theme switching coming soon" text with a working `<select>` for theme
2. **Theme options**: Dark (default), Light
3. **On change**: Set `document.documentElement.setAttribute('data-theme', theme)` and persist to `localStorage` key `veracity_theme`
4. **On app load** (App.svelte): Restore `data-theme` from localStorage, default to `'dark'`
5. **Respect system preference** as initial default: `prefers-color-scheme: dark/light`

### Acceptance criteria

- Theme dropdown works in Settings modal
- Switching themes changes the UI immediately
- Theme persists across page reloads
- Default theme respects system preference if no saved preference

## What NOT To Do

- Do NOT modify the theme CSS variable definitions themselves — only wire up the switching mechanism
- Do NOT add additional theme options beyond Dark and Light
- Do NOT change any component styling — this task is purely about the switching logic
