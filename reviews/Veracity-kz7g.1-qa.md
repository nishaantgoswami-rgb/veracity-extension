### Status: PASS

## Summary
Escalation implementation complete.

### Changes made:
1. **Sidebar.svelte**: Removed Sourcebook, Scout, Archive, and Updates buttons from both expanded and collapsed views. Only 4 canonical spine destinations remain: Monitor, Workbench, Workspaces, Settings. Renamed "Casefiles" to "Workspaces" in labels. Added workspace_detail to Workspaces button active state.
2. **Sidebar.svelte Props**: Narrowed currentView type to exclude `sources`, `discover`, `exports`.
3. **App.svelte**: Removed `sources`, `discover`, and `exports` routing blocks. Removed ExportsView import. Narrowed currentView type. Fixed "casefile" terminology to "workspace".
4. **App.svelte handleAddFeed**: Removed dead `currentView = 'discover'` assignment; now only sets `showFeedDiscovery = true` (demoted under feed view).
5. **investigation/Sidebar.svelte**: Removed Sourcebook nav item, renamed "Casefiles" to "Workspaces", added Settings nav item.
6. **types.ts**: Updated ViewState to reflect canonical spine views.

## Validation
- `bun run check`: 0 errors in modified files (48 pre-existing errors in unrelated files)
- `cargo check --workspace --exclude veracity-desktop`: PASS
- `docker compose config --quiet`: PASS
