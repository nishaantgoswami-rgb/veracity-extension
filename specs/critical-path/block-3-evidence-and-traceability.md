# Block 3: Evidence ingestion and source traceability

## Overview

Turn workspaces into evidence-centered durable objects instead of link-and-note containers. This block adds artifact ingestion, clearer evidence objects, and source-grounded traceability for generated outputs and saved findings.

## References

- `docs/ProductMVPScope.md`
- `docs/ProductConceptModel.md`
- `docs/ProductNorthStar.md`
- `docs/RuntimeAndWebMigrationPlan.md`
- `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- `specs/critical-path/investigation-engine-integration-contract.md`
- `crates/service/src/analysis.rs`
- `crates/service/src/workspace.rs`
- `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte`

## Files to Modify

- `crates/service/src/workspace.rs` — add artifact/evidence oriented operations beyond links and notes.
- `crates/service/src/analysis.rs` and supporting core extraction pipeline code — preserve raw vs extracted vs synthesized state.
- `crates/api/src/routes/api/workspaces.rs` and related types — expose artifact/evidence state.
- `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte` — add real evidence and artifact handling.
- `crates/desktop/ui/src/lib/types.ts` — expand durable workspace/evidence contract.

## Implementation Details

### 1. Artifact coverage

V1 artifact support must include:

- links,
- notes,
- uploaded documents,
- basic audio/video attachments.

### 2. Evidence-first workspace state

Generated outputs and saved findings must expose traceable origins:

- source URL or artifact origin,
- extracted content references,
- evidence relationships,
- distinction between raw content, extracted content, and synthesis.

### 3. Workspace views

The `Evidence` and `Sources` views must become first-class product views rather than secondary lists.

## Acceptance Criteria

- [ ] Workspaces support links, notes, and document artifacts as durable evidence inputs.
- [ ] Workspace evidence state is separate from workspace notes.
- [ ] Generated summaries or findings can point back to source origin.
- [ ] Raw content, extracted content, and synthesis are represented distinctly in the contract.
- [ ] Evidence and sources are visible from the canonical workspace UI.

## Dependencies

- Depends on: Block 2
- Blocks: Block 6
