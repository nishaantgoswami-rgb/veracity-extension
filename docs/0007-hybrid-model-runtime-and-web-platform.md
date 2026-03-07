# ADR-0007: Hybrid model runtime and web platform architecture

- **Status:** Accepted
- **Date:** 2026-03-07
- **Deciders:** Core team
- **Technical Story:** Support cutting-edge hosted models, lightweight local capabilities, and a first-class web product without keeping Ollama on the critical path
- **Supersedes:** ADR-0004
- **Superseded by:** None

## Context

Veracity started as a desktop-first system with local Ollama-based analysis. That was a reasonable starting point for privacy and experimentation, but it no longer matches the product direction.

Current constraints:

- `crates/desktop/src/commands.rs` still centers analysis flows around Ollama-shaped behavior.
- `crates/core/src/ingestion/content_scraper.rs` already performs deterministic article extraction with `readability`, which means some current LLM work should not be LLM work at all.
- The product now needs access to frontier hosted models across many providers, not just Ollama or OpenAI-compatible endpoints.
- Veracity must also become a web product on `veracity.life`, which requires a server-backed execution path.
- The app still needs a privacy-respecting offline story, but local runtime must become optional and lighter-weight.

## Decision

Adopt a hybrid architecture with four rules.

### 1. Deterministic extraction comes before model reasoning

Article fetching, canonical URL resolution, redirect handling, boilerplate removal, content extraction, and basic weak-source detection must be deterministic pipeline steps inside `veracity-core`.

These steps should not require Ollama or any other LLM provider.

### 2. Veracity uses a capability-based provider layer

Model integrations must be expressed by capability, not by UI-specific branching.

Core capabilities include:

- chat completion
- structured extraction
- reasoning
- summarization
- embeddings
- reranking

Providers advertise supported capabilities, model families, streaming support, context limits, and authentication requirements.

### 3. Hosted frontier models are the default for web and signed-in desktop

The default product path uses server-backed hosted providers so Veracity can support cutting-edge models without requiring a local runtime install.

Ollama remains supported as an optional local endpoint for users who explicitly want that workflow.

### 4. Embedded local models are narrow and optional

Embedded local models are allowed only for bounded tasks such as:

- embeddings
- reranking
- lightweight source or rhetoric classification

Veracity should not embed a general-purpose reasoning model as the primary research engine.

## Platform Direction

- `crates/core` remains the source of truth for ingestion, provenance, and research domain logic.
- `crates/api` becomes the canonical public backend for `api.veracity.life`.
- `crates/server` functionality should be folded into `crates/api` over time rather than maintained as a parallel public backend.
- Tauri remains a supported client shell, not the center of the architecture.
- The Svelte frontend becomes a shared client surface for both desktop and web.

## Consequences

Positive:

- Veracity can ship a smoother default experience with no Ollama dependency.
- Hosted providers can track frontier model releases more quickly.
- The same research workflow can power desktop and web.
- Local/offline support remains possible without forcing all users into heavy local inference.

Trade-offs:

- Server-side provider orchestration, auth, and billing become more important.
- Privacy guarantees must become explicit per mode: hosted, BYOK, and local/offline.
- The codebase needs a cleanup pass to remove desktop-command provider logic and replace it with reusable core and API services.
