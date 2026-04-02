# Block 2: Promotion flow and canonical workspace contract

## Overview

Build the durable state contract that the product spine depends on. Workbench promotion must create a persisted workspace, preserve context, persist template choice, and expose the four mandatory views: `Summary`, `Analysis`, `Sources`, and `Evidence`. This block is the contract baseline for monitor, traceability, and transport parity work.

## References

- `docs/ProductMVPScope.md`
- `docs/ProductConceptModel.md`
- `docs/0017-workspace-promotion-contract.md`
- `docs/0019-workspace-behavioral-types-and-engine-activation.md`
- `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- `specs/critical-path/block-2-execution-breakdown.md`
- `specs/critical-path/promotion-api-contract.md`
- `specs/critical-path/investigation-engine-integration-contract.md`
- `crates/service/src/workspace.rs`
- `crates/api/src/routes/api/workspaces.rs`
- `crates/desktop/src/commands.rs`
- `crates/desktop/ui/src/lib/components/WorkspaceLibrary.svelte`
- `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte`
- `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte`

This block must preserve behavioral differences through `workspace_type`; it does not flatten `research` and `investigation` into purely presentational templates.

## Files to Modify

- `crates/service/src/workspace.rs` — add promotion-oriented workspace operations and complete template persistence.
- `crates/api/src/routes/api/workspaces.rs` — expose the canonical workspace contract over HTTP.
- `crates/desktop/src/commands.rs` and `crates/desktop/src/main.rs` — add missing desktop command coverage for workspace detail and promotion flows.
- `crates/desktop/ui/src/lib/transport/tauri.ts` — remove workspace detail fallback behavior and call real commands.
- `crates/desktop/ui/src/lib/components/WorkspaceLibrary.svelte` — create workspace using actual template metadata.
- `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte` — rebuild around `Summary`, `Analysis`, `Sources`, and `Evidence`.
- `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte` — make promotion create persisted workspaces and navigate to their real detail surface.

## Implementation Details

### 1. Promotion payload

Promotion must preserve:

- initiating query or title,
- selected template,
- promoted sources,
- promoted findings or notes,
- any initial summary seed,
- origin metadata needed for re-entry and monitoring.

### 2. Canonical workspace detail shape

Workspace detail responses must include enough state for all four core views, not just counts plus notes and sources.

The contract must also carry behavioral fields needed for `investigation` workspaces, including engine eligibility/status and re-entry metadata.

### 3. Template persistence

Workspace template selection in the UI must be stored in backend state and returned on every transport path.

## Acceptance Criteria

- [ ] Promotion from Workbench creates a persisted workspace with carried-over context.
- [ ] Direct workspace creation persists template choice.
- [ ] Workspace detail supports `Summary`, `Analysis`, `Sources`, and `Evidence`.
- [ ] Desktop and HTTP transports return equivalent workspace detail contracts.
- [ ] No desktop transport fallback fabricates placeholder workspace detail.

## Dependencies

- Depends on: Block 1
- Blocks: Blocks 3, 4, 5, and 6
