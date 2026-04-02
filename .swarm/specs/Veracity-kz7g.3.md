# Evidence ingestion and source traceability

## Target File

`crates/service/src/workspace.rs`

## What To Do

1. Extend `crates/service/src/workspace.rs` beyond links and notes so the workspace service exposes canonical evidence-oriented operations aligned with ADR-0020: support durable artifact or evidence inputs in a way that clearly separates source records, extracted evidence, and synthesized workspace outputs.
2. Update `crates/service/src/types.rs` and `crates/api/src/routes/api/workspaces.rs` so the workspace contract can carry evidence-oriented state instead of only counts, notes, and sources.
3. Update `crates/service/src/analysis.rs` and any directly involved extraction pipeline code so raw content, extracted content, and synthesized output remain distinct and can be referenced from workspace state.
4. Update `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte` and `crates/desktop/ui/src/lib/types.ts` so `Evidence` and `Sources` become first-class workspace views rather than secondary lists, and generated findings can point back to source origin.
5. Keep the implementation aligned with `docs/0020-canonical-workspace-data-model-and-evidence-contract.md` and `specs/critical-path/investigation-engine-integration-contract.md`.
6. Run `cargo check -p veracity-service -p veracity-api` and `cd crates/desktop/ui && bun run check`.

## What NOT To Do

- Do not collapse raw, extracted, and synthesized evidence into one opaque field.
- Do not make the evidence model article-only; it must be workspace-scoped.
- Do not leak raw engine-internal Cognee models directly into the frontend contract.
