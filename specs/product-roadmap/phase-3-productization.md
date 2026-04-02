# Phase 3: Productization, Accounts, and Commercial Readiness

## Overview

Phase 3 makes the product durable for real users, not just feature-complete in isolated sessions. It covers account continuity, billing and plan enforcement, sync, export and handoff, operational visibility, and the release hardening needed to support ongoing usage.

## Roadmap Mapping

- Roadmap phase epic: `Veracity-hiq9.4`
- Child epics:
  - `Veracity-hiq9.4.1` — Export and handoff workflows
  - `Veracity-hiq9.4.2` — Account and session lifecycle
  - `Veracity-hiq9.4.3` — Operational diagnostics and launch hardening
  - `Veracity-hiq9.4.4` — Sync and cross-device continuity
  - `Veracity-hiq9.4.5` — Commercial gating and billing experience

## References

- `docs/ProductCompletionRoadmap.md`
- `docs/ProductMVPScope.md`
- `docs/ProductUserJourney.md`
- `docs/0013-health-diagnostics.md`
- `docs/RuntimeAndWebMigrationPlan.md`

## Scope

- account lifecycle polish
- session continuity and device continuity
- billing and plan enforcement
- sync and conflict handling across devices
- export and handoff workflows
- launch validation artifacts and operational diagnostics
- UX hardening in settings and account surfaces

## Planned Child Workstreams

### 1. Account and session lifecycle

Create a concrete workstream for sign-in, session management, account recovery, and trustworthy continuity between desktop and web.

Mapped bead: `Veracity-hiq9.4.2`

### 2. Sync and continuity

Create a concrete workstream for workspace and monitor continuity across devices, including conflict handling and offline/online boundaries.

Mapped bead: `Veracity-hiq9.4.4`

### 3. Commercial gating and billing integration

Create a concrete workstream that turns billing infrastructure into actual product plan enforcement and account-aware UX.

Mapped bead: `Veracity-hiq9.4.5`

### 4. Export and handoff workflows

Create a concrete workstream for exporting summary, evidence, and workspace artifacts into professional handoff formats.

Mapped bead: `Veracity-hiq9.4.1`

### 5. Launch hardening and operational readiness

Create a concrete workstream for launch review artifacts, diagnostics, supportability, and readiness verification.

Mapped bead: `Veracity-hiq9.4.3`

## Desired Outcomes

- users can trust that work persists across sessions and devices
- plans and entitlements map to actual product behavior
- workspace outputs can be exported and handed off cleanly
- operators and users have enough diagnostics to understand failures

## Acceptance Criteria

- [ ] Phase 3 is broken into concrete execution tracks with owners and specs.
- [ ] Account, sync, commercial, export, and operational concerns are all represented as first-class workstreams.
- [ ] Existing open epics in these areas are linked into the phase instead of remaining disconnected.

## Dependencies

- Depends on: V1 critical path completion
- Blocks: broad adoption and sustained usage without product fragility
