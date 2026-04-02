# ADR-0019: Workspace behavioral types and engine activation

- **Status:** Accepted
- **Date:** 2026-04-02
- **Deciders:** Core team
- **Technical Story:** Preserve a unified `Workspace` product noun without flattening the behavioral difference between research and investigation work
- **Supersedes:** None
- **Superseded by:** None

## Context

ADR-0016 correctly established `Workbench -> Workspace -> Monitor` as the canonical product spine and made `Workspace` the durable object name. That resolved product vocabulary drift, but it did not answer a harder architectural question: not all workspaces behave the same.

The current codebase and prior ADRs already encode two materially different durable behaviors:

- a workspace whose graph and evidence state change only through user-initiated research work,
- a workspace whose graph and evidence state may also evolve through an active researcher engine.

Treating that distinction as template presentation would create architectural drift:

- promotion contracts would not know whether to activate the engine,
- monitor semantics would be inconsistent,
- UI surfaces such as organism/activity views would have no contract boundary,
- later phases would need to retrofit behavior into a generic workspace contract.

At the same time, returning to separate durable object nouns such as `Focus` or `Investigation` would reintroduce the product fragmentation ADR-0016 was written to remove.

## Decision

Keep `Workspace` as the sole durable product noun, but add an explicit behavioral `workspace_type` contract that determines runtime behavior.

### 1. Canonical workspace type field

Every workspace has a persisted `workspace_type` field.

V1 supports exactly two types:

- `research`
- `investigation`

Template labels such as `Study`, `Matter`, `Dossier`, `Casefile`, and `Investigation` remain presentation metadata layered on top of the canonical workspace object.

### 2. Behavioral meaning of each workspace type

#### `research`

- durable workspace for user-driven research,
- evidence and analysis evolve from user actions, promoted work, and explicit refresh actions,
- may maintain structured evidence/claim state and a knowledge representation,
- does **not** run a continuously active researcher engine,
- monitor is optional and scoped to watched updates relevant to the workspace context.

#### `investigation`

- durable workspace for continuously evolving investigative work,
- supports all `research` capabilities,
- may run the Python researcher engine for autonomous enrichment,
- supports engine status and activity state as first-class fields,
- may expose investigation-specific surfaces such as engine activity and organism-style views.

### 3. Workspace type affects behavior, not identity

`workspace_type` controls behavior, available actions, and optional UI surfaces. It does not create a second durable object model.

This preserves one canonical object while making the research-vs-investigation distinction explicit and testable.

### 4. Engine activation rules

- Creating or promoting into a `research` workspace never auto-starts the researcher engine.
- Creating or promoting into an `investigation` workspace may start the engine immediately or leave it startable by explicit policy, but the contract must expose engine eligibility and status.
- Desktop and HTTP transports must expose the same engine-related fields for `investigation` workspaces.

### 5. Required workspace fields

The canonical workspace contract must support, at minimum:

- `workspace_type`
- `template`
- `status`
- `monitoring_enabled`
- `engine_status` for `investigation` workspaces
- re-entry metadata such as `last_reviewed_at`

### 6. Existing focus/KG infrastructure becomes an implementation concern

Existing `focus` and KG code may remain during migration, but it must converge into the workspace contract. `Focus` is not a competing user-facing durable object.

## Consequences

### Positive

- Block 2 can define a real workspace contract without flattening important behavior.
- Phase 2 can add richer research/investigation surfaces without introducing a second durable-object model.
- Engine activation, monitor semantics, and UI capabilities become explicit.

### Negative

- Workspace detail contracts become wider than a purely generic four-tab shell.
- Existing code using `focus` naming will need careful migration rather than simple renaming.

### Follow-on requirements

- Promotion and workspace detail specs must carry `workspace_type` explicitly.
- Monitor and re-entry contracts must understand `last_reviewed_at` and engine-derived changes.
- Engine integration must define how `investigation` workspaces seed and receive structured state.
