# Task 1: Define CSS Variable Token System

## Goal
Create a complete, semantic CSS variable system in `app.css` that supports multiple themes via `data-theme` attribute. This is the foundation — all other tasks depend on it.

## Files to modify
- `crates/desktop/ui/src/app.css`

## Requirements

1. **Restructure `:root` variables into `[data-theme="dark"]` block** (dark is default)
2. **Add `[data-theme="light"]` block** with appropriate light theme values
3. **Ensure `:root` sets `data-theme="dark"` defaults** so the app works without JS
4. **Complete token coverage** — every color used in any component must have a variable:

### Background tokens
- `--bg-primary` — main content area
- `--bg-secondary` — sidebar, cards
- `--bg-tertiary` — nested elements, hover states
- `--bg-hover` — interactive hover
- `--bg-elevated` — modals, dropdowns, popovers
- `--bg-input` — form inputs

### Text tokens
- `--text-primary` — headings, emphasis
- `--text-secondary` — body text
- `--text-tertiary` — secondary info
- `--text-muted` — placeholders, disabled
- `--text-inverse` — text on accent backgrounds

### Border tokens
- `--border-primary` — default borders
- `--border-subtle` — light separators
- `--border-hover` — hover state borders
- `--border-focus` — focus rings

### Accent tokens (these stay consistent across themes)
- `--accent-primary`, `--accent-primary-hover`
- `--accent-success`, `--accent-warning`, `--accent-danger`

### Glass/overlay tokens
- `--glass-bg`, `--glass-border` — semi-transparent overlays
- `--overlay-bg` — modal backdrops
- `--shadow-sm`, `--shadow-md`, `--shadow-lg`

### Scrollbar tokens
- `--scrollbar-thumb`, `--scrollbar-track`

4. **Remove ALL hardcoded colors from `app.css`** — every `#hex`, `rgb()`, `rgba()` must become a `var(--token)`
5. **Remove the hardcoded body gradient** — use `background: var(--bg-primary)`
6. **Keep the `data-font-size` zoom system** already in place

## Acceptance criteria
- [ ] `grep -P '#[0-9a-fA-F]{3,8}\b' app.css` returns ZERO matches outside `:root`/`[data-theme]` blocks
- [ ] `[data-theme="dark"]` and `[data-theme="light"]` both defined
- [ ] App renders correctly with dark theme (visual check)
- [ ] No CSS variable is undefined (check DevTools for unresolved vars)
