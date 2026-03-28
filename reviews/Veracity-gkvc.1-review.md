### Status: PASS

### Issue 1 (highest priority)
File: crates/desktop/ui/src/app.css:68
Problem: The dark theme selector uses a compound selector `[data-theme="dark"], :root:not([data-theme])` which works as default, but the light theme block will only apply when `data-theme="light"` is explicitly set. This is correct behavior per spec.
Fix: None needed — behavior is as intended.

### Summary
The implementation successfully fulfills all spec requirements:

1. **Restructured `:root` block**: Non-color variables (spacing, typography, layout, build) are in plain `:root` (lines 13-63); all color variables are in the `[data-theme="dark"]` block (lines 68-158).

2. **`:root { color-scheme: dark; }`**: Present at line 16.

3. **NEW semantic tokens in dark theme**: All 11 required tokens are present:
   - `--bg-elevated: #2d2d2d` (line 75)
   - `--bg-input: #1a1a1a` (line 76)
   - `--border-primary: rgba(255, 255, 255, 0.1)` (line 98)
   - `--border-subtle: rgba(255, 255, 255, 0.06)` (line 99)
   - `--border-hover: rgba(255, 255, 255, 0.18)` (line 100)
   - `--border-focus: rgba(255, 255, 255, 0.3)` (line 101)
   - `--text-inverse: #141414` (line 83)
   - `--overlay-bg: rgba(0, 0, 0, 0.6)` (line 129)
   - `--scrollbar-thumb: rgba(255, 255, 255, 0.12)` (line 132)
   - `--scrollbar-track: transparent` (line 133)
   - `--shadow-lg: 0 8px 32px rgba(0, 0, 0, 0.5)` (line 125)

4. **Light theme block**: Complete `[data-theme="light"]` block (lines 161-252) with all required tokens including:
   - All background colors (--bg-primary through --bg-input)
   - All text colors (--text-primary through --text-inverse)
   - Glass effects and border colors
   - Lighter shadow values
   - Scrollbar and overlay colors
   - Accent colors matching dark theme

5. **No hardcoded colors in style rules**: All style rules outside theme blocks use CSS variables (var(--*)).

6. **Body background**: Uses `var(--bg-primary)` with no gradients (line 319).

7. **Zoom system preserved**: The `[data-font-size]` zoom system is unchanged (lines 296-313).

**Validation Notes**:
- `npm run check` fails due to missing workspace dependencies (`@sveltejs/vite-plugin-svelte`), not a CSS issue. The CSS syntax is valid.
- No `.svelte` files were modified.
- Font-size and zoom system remain unchanged.
