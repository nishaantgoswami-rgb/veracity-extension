# Project canonical workspace detail response

## Target File

`crates/service/src/types.rs`

## What To Do

1. Replace the current count-only `WorkspaceDetail` contract in `crates/service/src/types.rs` with the canonical Block 2 detail shape required by the new specs: preserve the workspace metadata and add explicit `summary`, `analysis`, `sources`, and `evidence` sections plus behavioral fields such as `workspace_type`, `engine_status`, and `last_reviewed_at`.
2. Update `crates/service/src/workspace.rs` so `get_workspace_detail` builds that canonical detail response from the current persisted workspace state, current sources, current notes, and the investigation-aware workspace metadata from Block 2. Empty sections are acceptable where later blocks will fill richer evidence or analysis content.
3. Update the matching route and client contract definitions in `crates/api/src/routes/api/workspaces.rs` and `crates/desktop/ui/src/lib/types.ts` so the JSON shape is identical on both sides.
4. Keep `Summary`, `Analysis`, `Sources`, and `Evidence` as the mandatory sections even if some of them are placeholders for now.
5. Run `cargo check -p veracity-service -p veracity-api`.

## What NOT To Do

- Do not reintroduce a count-only fallback detail shape.
- Do not move monitor update lists into the core workspace detail contract.
- Do not add Phase 2 knowledge-graph UI types to this V1 detail payload unless they are already required by the canonical workspace fields.
