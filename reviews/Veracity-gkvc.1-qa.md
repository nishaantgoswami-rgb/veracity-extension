### Status: PASS

## Summary
Escalation implementation complete.

## Changes Made
- Restructured `:root` CSS variables: moved all color-related variables into `[data-theme="dark"]` block
- Added `:root { color-scheme: dark; }` as default
- Added 11 new semantic tokens to dark theme (`--bg-elevated`, `--bg-input`, `--border-primary`, `--border-subtle`, `--border-hover`, `--border-focus`, `--text-inverse`, `--overlay-bg`, `--scrollbar-thumb`, `--scrollbar-track`, `--shadow-lg`)
- Created complete `[data-theme="light"]` block with light palette values
- Replaced all hardcoded `rgba()` colors in style rules with `var(--token)` references (source badges, alerts, modal overlay, scrollbar)
- Non-color variables (spacing, typography, layout, z-index, transitions) remain in plain `:root`
- Font-size zoom system (`data-font-size`) preserved unchanged
- Body background kept as `var(--bg-primary)` — no gradients
- No `.svelte` component files modified

## Validation
- `cargo check --workspace`: PASS
- `docker compose config --quiet`: PASS
- `npm run check`: 51 pre-existing TypeScript errors in .svelte files (unrelated to CSS changes)
