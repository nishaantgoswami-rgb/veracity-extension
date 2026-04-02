# Wire shared frontend to canonical workspace contract

## Target File

`crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte`

## What To Do

1. Update `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte` to render the canonical Block 2 workspace detail contract instead of the current `summary | sources | notes | monitor` shape. The V1 core tabs must be `Summary`, `Analysis`, `Sources`, and `Evidence`, backed by the new detail payload.
2. Update the creation and promotion entry points in `crates/desktop/ui/src/lib/components/WorkspaceLibrary.svelte`, `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte`, and `crates/desktop/ui/src/lib/api.ts` so template and `workspace_type` flow through the canonical create and promotion contract instead of being dropped.
3. Update `crates/desktop/ui/src/lib/types.ts` usage in the affected components so the nested canonical detail response is consumed correctly and investigation-only fields such as `engine_status` can be displayed where appropriate.
4. Keep the monitor toggle or status visible, but do not make monitor updates one of the four canonical workspace tabs.
5. Run `cd crates/desktop/ui && bun run check`.

## What NOT To Do

- Do not keep `Notes` as a top-level canonical workspace tab.
- Do not delete monitor controls entirely; only move them out of the core workspace tab model.
- Do not introduce a second frontend object model that diverges from the canonical workspace contract.
