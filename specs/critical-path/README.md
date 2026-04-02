# Critical Path Completion Spec

## Goal

Close the minimum product loop required for Veracity V1 to feel complete:

1. start in Workbench,
2. promote meaningful work into a Workspace,
3. attach evidence and artifacts,
4. enable monitoring for selected workspaces,
5. return to a living workspace with preserved context.

## References

- Product north star: `docs/ProductNorthStar.md`
- MVP scope: `docs/ProductMVPScope.md`
- Information architecture: `docs/ProductInformationArchitecture.md`
- User journey: `docs/ProductUserJourney.md`
- Runtime plan: `docs/RuntimeAndWebMigrationPlan.md`
- ADR-0016: `docs/0016-canonical-product-spine.md`
- ADR-0017: `docs/0017-workspace-promotion-contract.md`
- ADR-0018: `docs/0018-shared-workspace-monitor-contract.md`
- ADR-0019: `docs/0019-workspace-behavioral-types-and-engine-activation.md`
- ADR-0020: `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
- ADR-0021: `docs/0021-runtime-and-transport-parity-architecture.md`

## Blocks

- Epic: `Veracity-kz7g`
- Swarm molecule: `Veracity-zi6v`
- Block 1: `specs/critical-path/block-1-product-spine.md`
- Block 2: `specs/critical-path/block-2-promotion-and-workspace.md`
- Block 3: `specs/critical-path/block-3-evidence-and-traceability.md`
- Block 4: `specs/critical-path/block-4-monitor-and-reentry.md`
- Block 5: `specs/critical-path/block-5-runtime-and-transport-parity.md`
- Block 6: `specs/critical-path/block-6-launch-readiness.md`
- Supplementary spec: `specs/critical-path/promotion-api-contract.md`
- Supplementary spec: `specs/critical-path/investigation-engine-integration-contract.md`

## Dependency shape

- Block 1 establishes canonical product vocabulary and shell navigation.
- Block 2 establishes the durable workspace contract and promotion path.
- Block 3 depends on Block 2.
- Block 4 depends on Blocks 1, 2, and 3.
- Block 5 depends on Block 2.
- Block 6 depends on Blocks 1 through 5.

## Exit criteria

- Workbench is the default home surface.
- Promotion creates a real persisted workspace with template metadata and four core views.
- Workspace supports evidence-first durable state, not just notes and links.
- Monitor is workspace-scoped and supports meaningful re-entry.
- Desktop and web expose the same launch-critical workspace and monitor behaviors.
- Release gates exist for launch-quality verification.
