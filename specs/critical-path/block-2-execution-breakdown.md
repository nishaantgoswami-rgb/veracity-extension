# Block 2 Execution Breakdown: Promotion and Canonical Workspace Contract

## Overview

This breakdown turns Block 2 into implementation-ready execution tracks. It exists because Block 2 is the architectural hinge between the V1 product spine and every later critical-path block.

The goal is to make promotion and workspace detail concrete across:

- persistence,
- service/API contracts,
- investigation-engine integration,
- desktop transport parity,
- shared frontend wiring.

## References

- `specs/critical-path/block-2-promotion-and-workspace.md`
- `specs/critical-path/promotion-api-contract.md`
- `specs/critical-path/investigation-engine-integration-contract.md`
- `docs/0017-workspace-promotion-contract.md`
- `docs/0019-workspace-behavioral-types-and-engine-activation.md`
- `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- `docs/0021-runtime-and-transport-parity-architecture.md`

## Execution Tracks

### Track 1: Canonical workspace persistence fields

Define and persist the minimal canonical workspace fields needed by the new contract:

- `workspace_type`
- `template`
- `status`
- `monitoring_enabled`
- `engine_status` where applicable
- `last_reviewed_at`

This track updates storage, repository interfaces, service types, and migrations as needed.

### Track 2: Promotion service and HTTP contract

Implement the promotion operation described in `promotion-api-contract.md`:

- service-layer promotion orchestration,
- `POST /api/workspaces/promote`,
- durable seeding of title/template/origin/seed data,
- error handling that preserves created workspaces even when post-create actions fail.

### Track 3: Investigation engine integration

Implement the `investigation`-specific behavior described in `investigation-engine-integration-contract.md`:

- engine-eligible workspace creation/promotion,
- engine start policy,
- engine status mapping,
- projection of engine-derived fields into canonical workspace state.

### Track 4: Workspace detail projection

Implement the canonical workspace detail response that powers the shared frontend:

- `Summary`
- `Analysis`
- `Sources`
- `Evidence`
- behavioral fields such as `workspace_type`, `engine_status`, and `last_reviewed_at`

This track does not need the final Phase 2 UX. It needs the canonical V1 contract.

### Track 5: Desktop command and transport parity

Remove the current desktop shortfalls by adding:

- Tauri command coverage for promotion and workspace detail,
- transport normalization between HTTP and Tauri,
- removal of fabricated/fallback workspace-detail responses.

### Track 6: Shared frontend wiring

Update the existing Svelte surfaces to use the canonical contract:

- workspace creation flow,
- promotion from research/workbench surfaces,
- workspace detail rendering,
- investigation-aware workspace state where applicable.

## Suggested Dependency Order

1. Track 1
2. Tracks 2 and 3 in parallel after Track 1
3. Track 4 after Track 1 and Track 3
4. Track 5 after Tracks 2 and 4
5. Track 6 after Tracks 2, 4, and 5

## Acceptance Criteria

- [ ] Block 2 is decomposed into implementation-ready execution tracks.
- [ ] Every track maps to a concrete child issue under `Veracity-kz7g.2`.
- [ ] The execution order encodes the new ADRs and supplementary specs instead of relying on implicit assumptions.
