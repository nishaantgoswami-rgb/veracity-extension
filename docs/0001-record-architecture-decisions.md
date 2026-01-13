# ADR-0001: Record architecture decisions

- **Status:** Accepted
- **Date:** 2026-01-13
- **Deciders:** Core team
- **Technical Story:** Establish an auditable architecture log
- **Supersedes:** None
- **Superseded by:** None

## Context
Veracity will evolve across multiple platforms (Linux desktop first, then web and mobile) and will incorporate a multi-stage forensic pipeline (ingestion, primary-source tracing, narrative stripping, community annotation, storage).

Without a lightweight decision log, architectural choices will become tribal knowledge and will be repeatedly debated, re-litigated, or reversed without traceability.

## Decision
Adopt Architectural Decision Records (ADRs) using the Michael Nygard format and store them in-repo under `docs/adr/`.

- ADRs must be committed with code changes that introduce or materially change an architectural decision.
- ADRs must be immutable once accepted; changes require a new ADR that supersedes a prior one.

## Consequences
- Architecture discussions become reviewable and linkable in PRs.
- New contributors can quickly understand why decisions were made.
- The project can change direction without losing historical context.
