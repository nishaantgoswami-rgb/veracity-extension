# Veracity Product Completion Roadmap

## Goal

Preserve the full landscape of work required to take Veracity from its current partial state to a complete product, without losing context across implementation waves.

This roadmap is intentionally broader than the V1 critical path. It organizes the work into phases so the repo carries both:

- the immediate launch spine, and
- the post-launch and maturity work that should not disappear from planning context.

## Source Documents

- `docs/ProductNorthStar.md`
- `docs/ProductMVPScope.md`
- `docs/ProductInformationArchitecture.md`
- `docs/ProductUserJourney.md`
- `docs/RuntimeAndWebMigrationPlan.md`
- `docs/ResearchEngineRoadmap.md`
- `docs/0016-canonical-product-spine.md`
- `docs/0017-workspace-promotion-contract.md`
- `docs/0018-shared-workspace-monitor-contract.md`
- `docs/0019-workspace-behavioral-types-and-engine-activation.md`
- `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- `docs/0021-runtime-and-transport-parity-architecture.md`
- `specs/product-roadmap/README.md`

## Roadmap Structure

### Phase 1: V1 Product Spine Completion

Goal: make Veracity feel complete as a launchable product.

This phase closes the core loop:

1. start in Workbench,
2. promote into Workspace,
3. attach evidence and artifacts,
4. enable workspace monitoring,
5. re-enter updated work through Monitor.

Scope:

- canonical product navigation
- workspace promotion and durable-state contract
- evidence ingestion and traceability
- monitor relevance and workspace re-entry
- runtime and transport parity for critical flows
- launch-readiness validation

Primary epic:

- `Veracity-kz7g` — V1 critical path completion

Supporting phase-1 contracts:

- `specs/critical-path/promotion-api-contract.md`
- `specs/critical-path/investigation-engine-integration-contract.md`

### Phase 2: Differentiated Analysis and Investigation Surfaces

Goal: move beyond a competent launch product into Veracity's real moat: evidence-first comparative and investigative reasoning.

Scope:

- source tracing and recursive following
- claim cards and structured verdicts
- provenance chain display
- narrative mapping and evidence-map views
- knowledge graph visualization
- stronger investigation workspace and war-room experiences
- monitor-driven continuous re-evaluation where it materially improves investigative work

Current related epics/issues:

- `Veracity-0ww5` — Core Feature Gaps
- `Veracity-wjsh` — Swarm: Phase 2: Scholar's Desk — Research Focus View
- `Veracity-2m6b` — Swarm: Phase 3: War Room — Investigation Focus View
- `Veracity-1vlh` — Swarm: Phase 4: Advanced Views & Synchronization
- `Veracity-qhk5` — Investigation UX: beyond chat — full-screen investigation workspace

Detailed phase spec:

- `specs/product-roadmap/phase-2-differentiated-analysis.md`

### Phase 3: Productization, Accounts, and Commercial Readiness

Goal: make the product support real users across devices, plans, and operational environments.

Scope:

- account lifecycle polish
- billing and plan enforcement
- sync and continuity across devices
- export and handoff flows
- operational diagnostics and launch validation artifacts
- UX hardening in settings and core account surfaces

Current related epics/issues:

- `Veracity-ninm` — Billing & Subscription Infrastructure
- `Veracity-1ff5` — UX Audit Fixes
- `Veracity-04c7` — Add product outcome validation artifacts
- `Veracity-o686` — Launch readiness: fix UX and data flow gaps

Detailed phase spec:

- `specs/product-roadmap/phase-3-productization.md`

Child epics created:

- `Veracity-hiq9.4.1` — Export and handoff workflows
- `Veracity-hiq9.4.2` — Account and session lifecycle
- `Veracity-hiq9.4.3` — Operational diagnostics and launch hardening
- `Veracity-hiq9.4.4` — Sync and cross-device continuity
- `Veracity-hiq9.4.5` — Commercial gating and billing experience

### Phase 4: Advanced Research Workflows and Ecosystem Surfaces

Goal: expand the product beyond the launch spine into durable professional research workflows.

Scope:

- advanced export formats and dossiers
- richer claims, timelines, and forensics views
- extension-assisted capture and investigation continuity
- API and workflow surfaces for external systems
- deeper corpus and saved-research operations
- advanced audio/video and document workflows beyond MVP basics

This phase will likely absorb future roadmap branches from `docs/ResearchEngineRoadmap.md` V2/V3 and any extension/API-specific epics.

Detailed phase spec:

- `specs/product-roadmap/phase-4-advanced-workflows.md`

Child epics created:

- `Veracity-hiq9.3.1` — Dossiers and professional output packages
- `Veracity-hiq9.3.2` — Claims, timelines, and advanced analytical views
- `Veracity-hiq9.3.3` — Browser extension capture and continuity
- `Veracity-hiq9.3.4` — Public API and workflow integrations
- `Veracity-hiq9.3.5` — Corpus and multimodal expansion

### Phase 5: Team, Enterprise, and Governance Maturity

Goal: support shared investigations, controlled deployments, and regulated environments without distorting the individual-user product spine.

Scope:

- team collaboration and shared workspaces
- roles and permissions
- audit trails and governance features
- deployment controls and self-hosting maturity
- enterprise integrations and compliance features

This phase is intentionally later than the product-spine work. The repo should keep it visible, but it should not preempt V1 closure.

Detailed phase spec:

- `specs/product-roadmap/phase-5-team-enterprise.md`

Child epics created:

- `Veracity-hiq9.5.1` — Shared workspace collaboration
- `Veracity-hiq9.5.2` — Roles, permissions, and membership model
- `Veracity-hiq9.5.3` — Audit trails and evidence governance
- `Veracity-hiq9.5.4` — Deployment and self-hosting maturity
- `Veracity-hiq9.5.5` — Enterprise integrations and compliance controls

## Sequencing Principles

1. Close the launch spine before broadening the product surface.
2. Preserve one canonical durable object model: `Workspace`.
3. Treat transport parity as product work, not infrastructure cleanup.
4. Add differentiated analysis only after the underlying durable workflow is trustworthy.
5. Keep enterprise concerns visible, but sequenced behind product coherence.

## Mapping to Beads

Top-level roadmap epic:

- `Veracity-hiq9` — Product completion roadmap

Phase epics:

- `Veracity-hiq9.1` — Phase 1: V1 product spine completion
- `Veracity-hiq9.2` — Phase 2: differentiated analysis and investigation surfaces
- `Veracity-hiq9.3` — Phase 4: advanced research workflows and ecosystem surfaces
- `Veracity-hiq9.4` — Phase 3: productization, accounts, and commercial readiness
- `Veracity-hiq9.5` — Phase 5: team, enterprise, and governance maturity

## What This Prevents

Without this roadmap, the V1 critical-path epic can be mistaken for the whole product. With this roadmap, the repo now preserves both:

- what must ship first, and
- what still matters after launch.
