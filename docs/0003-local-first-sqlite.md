# ADR-0003: Local-first storage via SQLite

- **Status:** Superseded
- **Date:** 2026-01-13
- **Deciders:** Core team
- **Technical Story:** Privacy-first provenance DB and offline mode
- **Supersedes:** None
- **Superseded by:** ADR-0008 (Knowledge Graph Architecture with TypeDB — server-side only)

## Context
Veracity stores structured claims, evidence chains, annotations, model outputs, and user subscriptions.

A primary product promise is local-first privacy and offline operation for desktop/mobile.

## Decision
Use SQLite as the default embedded datastore for desktop/mobile clients.

- Use WAL mode where appropriate.
- Maintain a clean storage abstraction so the web backend can use PostgreSQL (or another DB) without rewriting core domain logic.

## Consequences
- Simple deployment: no external DB service required.
- Excellent local performance for reads; write concurrency requires discipline (queue writes, avoid long transactions).
- The hosted web backend will likely use PostgreSQL for high-concurrency workloads.
