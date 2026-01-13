# ADR-0005: Integrate Community Notes (code + data)

- **Status:** Proposed
- **Date:** 2026-01-13
- **Deciders:** Core team
- **Technical Story:** Add a decentralized correction/annotation signal
- **Supersedes:** None
- **Superseded by:** None

## Context
Veracity aims to avoid institutional “authority-based” truth claims, but still needs scalable correction signals and transparent annotation.

Community Notes provides open documentation/code and public data exports that can be consumed to attach notes to URLs and claims.

## Decision
Integrate Community Notes as one input signal:
- Sync public datasets on a schedule.
- Match notes to articles/URLs and display them as annotations.
- Keep the scoring pipeline modular so Veracity can later support multiple note sources and/or its own community system.

## Consequences
- Adds valuable, transparent annotations without relying on traditional newsroom fact-check desks.
- Requires ongoing maintenance to handle dataset format changes, URL normalization issues, and matching edge cases.
- Must clearly communicate to users that notes are a signal, not an oracle.
