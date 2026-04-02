# ADR-0018: Shared workspace and monitor contract across desktop and web

- **Status:** Proposed
- **Date:** 2026-04-02
- **Deciders:** Core team
- **Technical Story:** Eliminate transport-specific workspace and monitor behavior so the same product ships on desktop and web
- **Supersedes:** None
- **Superseded by:** None

## Context

The migration plan already establishes that Veracity needs one Svelte client surface and one canonical backend/API shape. In practice, workspace and monitor flows still diverge:

- HTTP routes expose richer workspace and monitor operations,
- desktop transport still contains missing command coverage and fallback behavior,
- UI components cannot rely on one durable contract across platforms,
- launch-critical user flows become harder to test end-to-end.

If desktop and web do not share the same workspace and monitor behavior, Veracity will continue to feel unfinished even if individual features exist on one side.

## Decision

Make the service and API contract canonical for workspace and monitor workflows, and require both desktop and web transports to implement it fully.

### 1. Canonical contract lives below the client shell

The canonical behavior for these workflows lives in `crates/service` and is exposed consistently through `crates/api` and desktop adapters:

- create workspace,
- promote work into workspace,
- get workspace detail,
- list/update sources,
- list/update evidence and analysis artifacts,
- toggle monitoring,
- fetch monitor updates,
- acknowledge, dismiss, or save updates.

### 2. Tauri commands are adapters, not alternate implementations

Desktop commands must be thin wrappers around the same service contract. They must not return reduced placeholder objects or omit contract fields that the HTTP path returns.

### 3. Monitor updates are part of workspace state continuity

Monitor is not a standalone content stream. Its contract is defined by workspace continuity:

- updates belong to watched workspaces,
- updates explain why they matter,
- users can jump from an update into workspace context,
- meaningful updates can be saved into workspace evidence or summary state.

### 4. Shipping criteria require transport parity for critical flows

No launch-critical workflow may be considered complete if it works only through HTTP or only through Tauri.

## Consequences

### Positive

- Desktop and web can share the same UX assumptions.
- Tests can validate one contract rather than multiple divergent behaviors.
- Workspace and monitor completeness becomes measurable.

### Negative

- Some current desktop transport code must be removed or replaced.
- Backend/service interfaces become stricter and must evolve deliberately.

### Follow-on requirements

- Add missing desktop commands for the full workspace/monitor contract.
- Remove transport fallbacks that fabricate incomplete workspace detail results.
- Add contract tests for workspace and monitor flows across desktop and HTTP transports.
