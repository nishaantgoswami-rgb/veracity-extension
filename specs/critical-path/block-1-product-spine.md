# Block 1: Canonical product spine and navigation

## Overview

Refactor the app shell so the product matches the source-of-truth model: `Workbench`, `Workspaces`, `Monitor`, and `Settings`. This block removes competing top-level concepts from the primary UX and makes `Workspace` the only durable object name. It is the foundation for every later critical-path block.

## References

- `docs/ProductNorthStar.md`
- `docs/ProductInformationArchitecture.md`
- `docs/0016-canonical-product-spine.md`
- `crates/desktop/ui/src/App.svelte`
- `crates/desktop/ui/src/lib/components/Sidebar.svelte`
- `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte`

## Files to Modify

- `crates/desktop/ui/src/App.svelte` — reduce shell views to the canonical top-level surfaces and route secondary utilities under them.
- `crates/desktop/ui/src/lib/components/Sidebar.svelte` — align navigation labels and view switching with the canonical spine.
- `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte` — remove conflicting top-level mental model from the inquiry/focus shell.
- `crates/desktop/ui/src/lib/types.ts` and related view enums — update shell state names to match canonical surfaces.

## Implementation Details

### 1. Canonical navigation

The app shell must expose exactly these primary destinations:

- `Workbench`
- `Workspaces`
- `Monitor`
- `Settings`

Secondary utilities such as discovery, exports, or source management may remain available, but they must not compete with the primary model.

### 2. Vocabulary cleanup

- `Workspace` is the durable object.
- `Casefile`, `Investigation`, `Study`, and similar terms are templates or presentation labels.
- `Focus` becomes an implementation detail to migrate away from, not a competing user-facing object.

### 3. Home-surface behavior

The app launches into Workbench and supports low-friction exploration without demanding durable state up front.

## Acceptance Criteria

- [ ] Primary navigation matches `Workbench`, `Workspaces`, `Monitor`, `Settings`.
- [ ] App launch lands in Workbench.
- [ ] `Workspace` is the canonical durable noun across the shell.
- [ ] Legacy feed/sourcebook/focus naming is removed or demoted from top-level navigation.
- [ ] Desktop and web shell state use the same navigation vocabulary.

## Dependencies

- Depends on: none
- Blocks: Blocks 2, 4, and 6
