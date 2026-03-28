# Define CSS Variable Token System

## Target File

`crates/desktop/ui/src/app.css`

## What To Do

1. Find the existing `:root` block with color variables (starts around line 9) and restructure:
   - Move all color-related variables into a `[data-theme="dark"]` block
   - Keep non-color variables (spacing, typography, layout, build) in plain `:root`
   - Add `:root { color-scheme: dark; }` as default

2. Add these NEW semantic tokens to the dark theme block:
   - `--bg-elevated: #2d2d2d`
   - `--bg-input: #1a1a1a`
   - `--border-primary: rgba(255, 255, 255, 0.1)`
   - `--border-subtle: rgba(255, 255, 255, 0.06)`
   - `--border-hover: rgba(255, 255, 255, 0.18)`
   - `--border-focus: rgba(255, 255, 255, 0.3)`
   - `--text-inverse: #141414`
   - `--overlay-bg: rgba(0, 0, 0, 0.6)`
   - `--scrollbar-thumb: rgba(255, 255, 255, 0.12)`
   - `--scrollbar-track: transparent`
   - `--shadow-lg: 0 8px 32px rgba(0, 0, 0, 0.5)`

3. Add a complete `[data-theme="light"]` block with light theme values:
   - `--bg-primary: #ffffff`, `--bg-secondary: #f5f5f5`, `--bg-tertiary: #ebebeb`, `--bg-hover: #e0e0e0`, `--bg-elevated: #ffffff`, `--bg-input: #f0f0f0`
   - `--text-primary: #1a1a1a`, `--text-secondary: #4a4a4a`, `--text-tertiary: #6a6a6a`, `--text-muted: #999999`, `--text-inverse: #ffffff`
   - `--glass-bg: rgba(255, 255, 255, 0.78)`, `--glass-border: rgba(0, 0, 0, 0.1)`
   - `--border-primary: rgba(0, 0, 0, 0.12)`, `--border-subtle: rgba(0, 0, 0, 0.06)`
   - `--overlay-bg: rgba(0, 0, 0, 0.3)`, `--scrollbar-thumb: rgba(0, 0, 0, 0.15)`
   - `--shadow-sm/md/lg` with lighter values
   - Keep accent colors same as dark theme

4. Replace EVERY remaining hardcoded color in app.css (outside theme blocks) with `var(--token)` references. Search for `#[0-9a-fA-F]` and `rgba(` patterns in style rules.

5. Keep the `body` background as `var(--bg-primary)` — no gradients.

6. Keep the `data-font-size` zoom system unchanged.

7. Run: `cd crates/desktop/ui && npm run check`

## What NOT To Do

- Do NOT modify any `.svelte` component files
- Do NOT change the font-size or zoom system
- Do NOT remove existing variable names — only add new ones and move into theme blocks
