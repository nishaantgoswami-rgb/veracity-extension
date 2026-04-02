# Canonical product spine and navigation

## Target File

`crates/desktop/ui/src/App.svelte`

## What To Do

1. Update the top-level shell state in `crates/desktop/ui/src/App.svelte` so the primary product surfaces are the canonical spine from Block 1: `Workbench`, `Workspaces`, `Monitor`, and `Settings`. Remove or demote competing top-level destinations such as feed-first, sourcebook-first, scout/discover, and archive/export-first navigation.
2. Update the primary sidebar navigation in `crates/desktop/ui/src/lib/components/Sidebar.svelte` so the labels and view switching match the canonical spine vocabulary. `Workspace` should be the durable noun; `Casefile`/`Investigation` should not remain competing top-level object names.
3. Update the investigation-specific shell in `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte` so inquiry/research/investigation behavior is subordinate to the canonical shell instead of presenting a separate top-level product model.
4. Update the shared frontend view and workspace types in `crates/desktop/ui/src/lib/types.ts` and any directly related view enums used by the shell so desktop and web share the same navigation vocabulary.
5. Keep Workbench as the default landing surface in `App.svelte`.
6. Run `cd crates/desktop/ui && bun run check`.

## What NOT To Do

- Do not implement promotion or workspace detail contracts in this bead.
- Do not remove secondary utilities entirely if they can be demoted under the canonical shell.
- Do not reintroduce `Focus` or feed-first naming as a competing top-level product model.
