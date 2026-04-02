# Investigation Engine Integration Contract

## Overview

Define how the Python investigation engine participates in the canonical workspace model without becoming a separate user-facing product world. This spec is a prerequisite for Block 2 and Block 3 because `investigation` workspaces, evidence projection, and monitor semantics all depend on it.

## References

- `docs/0014-investigation-engine-cognee.md`
- `docs/0019-workspace-behavioral-types-and-engine-activation.md`
- `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- `docs/0021-runtime-and-transport-parity-architecture.md`
- `engine/src/api/investigation_engine.py`
- `crates/api/src/routes/api/investigate.rs`

## Scope

- engine role in `investigation` workspaces
- seeding behavior at promotion time
- projection of engine outputs into canonical workspace state
- required V1 engine endpoints
- non-goals for V1

## Canonical rules

### 1. Engine participation is workspace-type-gated

Only `investigation` workspaces can run the Python investigation engine.

`research` workspaces may still reuse deterministic extraction and non-autonomous analysis, but they do not own a running researcher engine.

### 2. Engine input contract

When an `investigation` workspace is created or promoted, the system may pass the engine:

- `workspace_id`
- user identity / tenant scope
- initial promoted query or focus statement
- optional initial KG seed
- optional initial working-model seed
- any initial source/artifact references that should seed investigation context

### 3. Engine output contract

The engine may maintain richer internal memory, but V1 user-visible outputs must project into canonical workspace state as one or more of:

- source records,
- extracted evidence units,
- synthesized workspace outputs,
- engine activity / status metadata,
- monitor-relevant update events.

The engine does not own the final user-facing workspace schema.

### 4. Required V1 engine endpoints

V1 requires only these engine-facing operations:

- start engine for workspace
- pause engine for workspace
- resume engine for workspace
- stop engine for workspace
- stream engine events for workspace
- fetch engine status for workspace

Any additional engine-specific inquiry/research endpoints may exist, but they are not part of the V1 critical-path contract unless they directly support workspace promotion or continuity.

### 5. Engine events must be projectable

Engine SSE or status outputs must be mappable into:

- workspace activity feed items,
- monitor updates where relevant,
- evidence-save actions,
- engine health/status UI.

### 6. Investigation engine is not required for all V1 value

V1 completeness depends on a coherent product spine, not on every advanced autonomous engine behavior shipping immediately.

Therefore:

- Block 1 can proceed without engine work,
- Block 2 must define investigation-aware promotion and workspace type handling,
- Block 3 must define how engine-generated evidence lands in canonical workspace state,
- Block 4 must define how engine-derived changes surface through monitor/re-entry,
- Phase 2 may ship richer engine-native surfaces later.

## Non-goals for V1

- exposing raw Cognee internals directly to the shared client,
- making every workspace depend on the engine,
- requiring autonomous agent orchestration for baseline workspace usability,
- fully productizing all existing engine-side inquiry/research endpoints.

## Acceptance Criteria

- [ ] The role of the engine in `investigation` workspaces is explicit.
- [ ] Promotion-time seeding expectations are explicit.
- [ ] Engine outputs are defined as projections into canonical workspace state.
- [ ] V1-required engine endpoints are bounded and explicit.
- [ ] The spec prevents the engine from becoming a separate parallel product model.
