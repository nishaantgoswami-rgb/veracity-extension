### Status: PASS

## Summary
Escalation implementation complete.

### Changes Made
1. Split monolithic `:root` block into non-color `:root` (spacing, typography, layout) + `[data-theme="dark"]` color block
2. Added `color-scheme: dark` to `:root`
3. Added all 11 new semantic tokens to dark theme: `--bg-elevated`, `--bg-input`, `--border-primary`, `--border-subtle`, `--border-hover`, `--border-focus`, `--text-inverse`, `--overlay-bg`, `--scrollbar-thumb`, `--scrollbar-track`, `--shadow-lg`
4. Added complete `[data-theme="light"]` block with light values for all color variables
5. Replaced all hardcoded `rgba()` colors outside theme blocks with `var()` references
6. Updated `button.primary` color to use `var(--text-inverse)` for correct contrast in both themes
7. Font-size zoom system preserved unchanged
8. No `.svelte` files modified

### Validation
- `docker compose config --quiet`: PASS
- `cargo check --workspace`: Pre-existing Tauri frontendDist error (unrelated)
- `npm run check`: Pre-existing TS errors in .svelte files only, zero CSS errors
