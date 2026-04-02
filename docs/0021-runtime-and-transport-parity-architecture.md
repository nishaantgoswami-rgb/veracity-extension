# ADR-0021: Runtime and transport parity architecture

- **Status:** Accepted
- **Date:** 2026-04-02
- **Deciders:** Core team
- **Technical Story:** Make desktop and web share one launch-critical product contract while preserving deterministic extraction and optional engine-backed behavior
- **Supersedes:** None
- **Superseded by:** None

## Context

The runtime migration plan and ADR-0007 already moved Veracity away from a desktop-command-first architecture. But critical-path execution still lacks an ADR that states the transport and runtime rules directly enough for implementation.

Without that explicit decision, launch work can drift into:

- richer HTTP behavior than Tauri behavior,
- placeholder desktop adapters,
- UI-owned provider logic,
- research flows that bypass deterministic extraction,
- engine-backed investigation behavior that is present only on one transport path.

## Decision

Adopt a single launch-critical contract owned below the client shell.

### 1. Service and API contracts are canonical

Canonical behavior for launch-critical workflows lives in shared service/domain layers and is exposed consistently through the public API.

Launch-critical workflows include:

- workspace creation,
- promotion to workspace,
- workspace detail and updates,
- workspace evidence/source operations,
- monitor updates and actions,
- engine control/status for `investigation` workspaces,
- article extraction used by those workflows.

### 2. Tauri commands are adapters

Desktop commands are thin adapters to the same canonical contracts. They may translate transport details, but they may not fabricate reduced placeholders or omit fields needed by the shared Svelte frontend.

### 3. Deterministic extraction comes first

Article retrieval, canonical URL handling, redirect resolution, boilerplate removal, and baseline extraction must work without requiring an LLM runtime.

Model/runtime systems enrich the product after deterministic extraction; they do not replace it.

### 4. Capability-based provider layer remains below the UI

Provider/model selection is expressed through backend/core capabilities, not per-provider UI branching.

The client consumes a provider catalog and capability contract rather than hardcoding provider-specific behavior.

### 5. Investigation engine is an optional behavioral subsystem, not a second product backend

The Python investigation engine remains the runtime for autonomous investigation behaviors, but its user-visible outputs must be projected through the canonical workspace and monitor contracts.

### 6. Parity is a shipping requirement

No launch-critical workflow is complete unless desktop and web can exercise the same contract with equivalent behavior.

## Consequences

### Positive

- Launch work can be tested against one contract.
- Desktop/web parity becomes measurable.
- Deterministic extraction and engine-backed behavior can coexist cleanly.

### Negative

- Existing transport shortcuts and placeholder results must be removed.
- The API and service contracts must be treated as deliberate product interfaces rather than incidental wrappers.

### Follow-on requirements

- Add parity tests or parity review artifacts for launch-critical workflows.
- Add explicit promotion and engine integration specs.
- Update critical-path specs to reference this ADR before runtime/transport execution.
