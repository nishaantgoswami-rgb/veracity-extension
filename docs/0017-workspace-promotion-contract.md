# ADR-0017: Workspace promotion and durable-state contract

- **Status:** Proposed
- **Date:** 2026-04-02
- **Deciders:** Core team
- **Technical Story:** Make promotion into durable work a first-class contract instead of a UI-only gesture
- **Supersedes:** None
- **Superseded by:** None

## Context

The product promise depends on one key transition: temporary exploratory work becomes durable work without losing context.

Today, that transition is only partially implemented:

- workspace creation exists,
- some promotion UI exists,
- some inquiry/focus escalation exists,
- desktop and HTTP transports do not expose equivalent workspace functionality,
- template choice is not consistently persisted,
- the durable workspace shape does not yet line up with the product docs.

This creates a brittle experience where users can appear to promote work without receiving the full durable object the product promises.

## Decision

Define a single promotion contract that creates or updates a canonical workspace and materializes durable state immediately.

### 1. Promotion is a backend-owned operation

Promotion is not a frontend-only orchestration pattern. The service/backend layer owns the promotion contract so that desktop and web produce the same durable result.

The contract must accept enough input to preserve context from Workbench, including:

- title or derived title,
- template,
- source links,
- promoted findings or notes,
- optional generated summary seed,
- optional initiating session or inquiry metadata.

### 2. Every workspace exposes four core views

Every canonical workspace supports these durable sections:

- `Summary`
- `Analysis`
- `Sources`
- `Evidence`

Additional views such as `Claims`, `Timeline`, `Forensics`, and `Export` may be added later, but the four core views are mandatory for V1 completeness.

### 3. Promotion must preserve re-entry context

When a user promotes work, the resulting workspace must preserve:

- the initiating question,
- linked sources,
- attached artifacts,
- promoted findings or notes,
- enough metadata to support later re-entry and monitoring.

### 4. Template choice is persisted as workspace metadata

Template labels are not local UI decoration. They are persisted in the canonical workspace record and returned by both desktop and HTTP transports.

## Consequences

### Positive

- Workbench-to-Workspace becomes a trustworthy product transition.
- The workspace object gains a stable cross-platform contract.
- UI implementation can become thinner because promotion stops being custom client glue.

### Negative

- Existing desktop command and frontend transport gaps must be closed.
- Some current inquiry/focus flows will need migration into the canonical promotion path.

### Follow-on requirements

- Service and API endpoints must support create, promote, detail, and re-entry flows consistently.
- Tauri commands must mirror the same workspace contract instead of falling back to stubs.
- Workspace detail UI must be rebuilt around the four core views.
