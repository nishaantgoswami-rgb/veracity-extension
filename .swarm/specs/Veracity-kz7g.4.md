# Monitor relevance and workspace re-entry loop

## Target File

`crates/service/src/monitor.rs`

## What To Do

1. Extend `crates/service/src/monitor.rs` so monitor updates carry the richer V1 semantics from Block 4: impacted workspace, source, detection timestamp, why-it-matters explanation, and actionable state for acknowledge, dismiss, or save-as-evidence flows.
2. Update `crates/api/src/routes/api/monitor.rs` so the monitor routes expose the richer service contract instead of only the current minimal update shape.
3. Update the underlying monitor or workspace persistence path in `crates/core/src/storage/` so re-entry metadata such as `last_reviewed_at` and any additional monitor update state required by Block 4 can be stored.
4. Update `crates/desktop/ui/src/lib/components/MonitorPage.svelte` and `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte` so users can understand what changed, why it matters, and jump back into workspace context.
5. Keep the save-as-evidence behavior aligned with the Block 3 evidence contract; do not assume a separate monitor-only storage model.
6. Run `cargo check -p veracity-service -p veracity-api` and `cd crates/desktop/ui && bun run check`.

## What NOT To Do

- Do not keep monitor as a generic update list with no explanation field.
- Do not make monitor a feed-reader-first surface detached from workspaces.
- Do not implement save-as-evidence against a separate ad hoc data model.
