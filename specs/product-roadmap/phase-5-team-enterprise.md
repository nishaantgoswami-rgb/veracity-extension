# Phase 5: Team, Enterprise, and Governance Maturity

## Overview

Phase 5 prepares Veracity for shared investigations, controlled deployments, and regulated environments. This work should build on a finished individual-user product instead of papering over foundational gaps with enterprise features.

## Roadmap Mapping

- Roadmap phase epic: `Veracity-hiq9.5`
- Child epics:
  - `Veracity-hiq9.5.1` — Shared workspace collaboration
  - `Veracity-hiq9.5.2` — Roles, permissions, and membership model
  - `Veracity-hiq9.5.3` — Audit trails and evidence governance
  - `Veracity-hiq9.5.4` — Deployment and self-hosting maturity
  - `Veracity-hiq9.5.5` — Enterprise integrations and compliance controls

## References

- `docs/ProductCompletionRoadmap.md`
- `docs/ProductMVPScope.md`
- `docs/ResearchEngineRoadmap.md`

## Scope

- shared workspaces and collaboration
- roles, permissions, and membership models
- audit trails and evidence governance
- deployment controls and self-hosting maturity
- enterprise integrations and compliance-oriented capabilities

## Planned Child Workstreams

### 1. Shared workspace collaboration

Add multi-user collaboration semantics to workspaces and related durable objects.

Mapped bead: `Veracity-hiq9.5.1`

### 2. Roles, permissions, and membership

Define how access is granted, constrained, revoked, and audited across shared workspaces.

Mapped bead: `Veracity-hiq9.5.2`

### 3. Audit trails and governance

Support change history, evidence handling traceability, and governance-oriented controls.

Mapped bead: `Veracity-hiq9.5.3`

### 4. Deployment and self-hosting maturity

Support controlled environments, deployment policies, and self-hosting expectations for organizational use.

Mapped bead: `Veracity-hiq9.5.4`

### 5. Enterprise integrations and compliance

Support SSO, directory integrations, retention requirements, and other enterprise procurement blockers where strategically justified.

Mapped bead: `Veracity-hiq9.5.5`

## Desired Outcomes

- teams can collaborate without weakening evidence integrity
- organizations can control access, retention, and deployment shape
- governance and compliance concerns are visible and actionable instead of bolted on later

## Acceptance Criteria

- [ ] Phase 5 is broken into concrete execution tracks with clear enterprise boundaries.
- [ ] Team and enterprise features build on the canonical workspace model.
- [ ] Governance and deployment concerns are represented separately from consumer-grade UX work.

## Dependencies

- Depends on: a trustworthy single-user product spine and post-launch productization
- Blocks: organizational adoption from becoming improvised custom work
