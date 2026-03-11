# ADR-0004: Local LLM inference by default

- **Status:** Superseded
- **Date:** 2026-01-13
- **Deciders:** Core team
- **Technical Story:** De-fluffing and claim extraction without cloud dependency
- **Supersedes:** None
- **Superseded by:** ADR-0012 (LLM Cost Routing — architecture is now server-side with provider routing)

## Context
The app must help users extract factual assertions, identify rhetorical manipulation, and summarize evidence.

Cloud LLM calls introduce privacy risk, cost variability, and availability/policy risk.

## Decision
Default to local LLM inference for:
- De-fluffing (emotion/spin removal)
- Claim extraction
- Narrative frame classification (assistive)

Allow an opt-in cloud provider integration later behind explicit user consent.

## Consequences
- Users with low-end machines may see slower processing.
- Privacy posture improves because raw articles/notes need not leave the device.
- Local model management (download, updates) becomes a product responsibility.
