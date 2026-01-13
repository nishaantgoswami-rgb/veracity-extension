# ADR-0002: Use Tauri v2 + Rust core

- **Status:** Accepted
- **Date:** 2026-01-13
- **Deciders:** Core team
- **Technical Story:** One codebase for desktop now; preserve a path to web/mobile
- **Supersedes:** None
- **Superseded by:** None

## Context
Veracity is Linux-first, but product requirements include future delivery on Windows/macOS, a web version, and later mobile.

The core IP is the “Truth Engine” (retrieval + parsing + de-fluffing + provenance + evidence chain logic). That core must be reusable across targets.

## Decision
Use **Tauri v2** for the desktop shell and build the processing logic as a shared Rust crate (`crates/core`).

- Desktop (Tauri) calls into `crates/core` directly.
- Web will later wrap `crates/core` inside an HTTP service (e.g., Axum), providing the same capabilities via an API.
- Mobile will reuse `crates/core` with platform-specific glue where required.

## Consequences
- Desktop builds remain small and performant while keeping native integration capabilities.
- The Rust core stays portable and testable without UI.
- Some platform-specific functionality (especially on mobile) may require native Kotlin/Swift shims.
