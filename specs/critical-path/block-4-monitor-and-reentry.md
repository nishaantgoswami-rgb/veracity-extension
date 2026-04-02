# Block 4: Monitor relevance and workspace re-entry loop

## Overview

Make Monitor a workspace-scoped update system that helps users return to the right durable context. This block upgrades monitor from an update list into a re-entry workflow with relevance, explanation, and evidence-saving actions.

## References

- `docs/ProductUserJourney.md`
- `docs/ProductInformationArchitecture.md`
- `docs/0018-shared-workspace-monitor-contract.md`
- `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- `crates/service/src/monitor.rs`
- `crates/api/src/routes/api/monitor.rs`
- `crates/desktop/ui/src/lib/components/MonitorPage.svelte`
- `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte`

## Files to Modify

- `crates/service/src/monitor.rs` — enrich update semantics around relevance and workspace continuity.
- `crates/api/src/routes/api/monitor.rs` — expose richer update actions and fields.
- `crates/desktop/ui/src/lib/components/MonitorPage.svelte` — add why-it-matters and action-oriented re-entry UX.
- `crates/desktop/ui/src/lib/components/WorkspaceDetail.svelte` — surface what changed since last review.
- monitor storage/repository code in `crates/core/src/storage/` — persist any new update metadata or states.

## Implementation Details

### 1. Monitor is workspace-scoped

Each update must identify:

- impacted workspace,
- source,
- detection timestamp,
- why it matters,
- available actions.

### 2. Action model

V1 monitor actions must support at least:

- open impacted workspace,
- acknowledge or dismiss,
- save as evidence when appropriate.

### 3. Re-entry state

On reopening a workspace, the user must be able to see what changed and what matters now.

This requires explicit `last_reviewed_at`-style state and evidence/output timestamps in the workspace or monitor contract.

## Acceptance Criteria

- [ ] Monitor only represents watched workspace updates.
- [ ] Update cards explain why they matter.
- [ ] Users can jump directly from an update into workspace context.
- [ ] Users can acknowledge or save meaningful updates into durable state.
- [ ] Workspace re-entry surfaces what changed since the last review.

## Dependencies

- Depends on: Blocks 1, 2, and 3
- Blocks: Block 6
