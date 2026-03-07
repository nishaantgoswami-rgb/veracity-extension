# Veracity Runtime and Web Migration Plan

## Outcome

Move Veracity from a desktop app with Ollama-centered analysis into a shared research platform that:

- uses deterministic extraction before any LLM call,
- supports frontier hosted models through a real provider layer,
- keeps local runtimes optional,
- adds lightweight embedded offline capabilities where they actually help,
- and ships the same research workflow on desktop and `veracity.life`.

## Target Architecture

```text
Svelte Client (Web + Tauri)
  -> transport adapter
  -> api.veracity.life for hosted mode
  -> local core path for offline desktop mode

veracity-core
  -> ingestion and content extraction
  -> provenance and evidence pipeline
  -> provider capability interfaces
  -> research orchestration

Optional runtimes
  -> hosted providers (default)
  -> BYOK providers
  -> local endpoint providers (Ollama, LM Studio)
  -> embedded task models for offline desktop only
```

## Guiding Rules

1. Do not use an LLM to do deterministic cleanup work.
2. Do not make desktop-only assumptions in shared research logic.
3. Do not hardcode provider behavior in the UI.
4. Do not embed a general-purpose reasoning model in the installer.
5. Keep the same core research objects across desktop and web: workspace, session, source, claim, evidence chain, synthesis artifact.

## Workstream 1: Deterministic extraction pipeline

Goal: remove Ollama from the critical path for article cleaning and source preparation.

Use the existing `readability` work in `crates/core/src/ingestion/content_scraper.rs` as the base, then expand it into a real content pipeline.

Recommended additions in `crates/core`:

- `crates/core/src/content/mod.rs`
- `crates/core/src/content/article_pipeline.rs`
- `crates/core/src/content/canonical_url.rs`
- `crates/core/src/content/source_classifier.rs`
- `crates/core/src/content/weak_signals.rs`

Responsibilities:

- resolve redirects and canonical URLs
- normalize article URLs, especially aggregators like Google News
- extract readable text, title, byline, publish date, and links
- detect boilerplate, low-information pages, and thin content
- flag weak sourcing heuristically before model use

Immediate code shifts:

- make `defluff_article` in `crates/desktop/src/commands.rs` call deterministic extraction first
- stop treating text cleanup as an Ollama-only concern
- preserve extracted raw content and cleaned content separately in storage

## Workstream 2: Capability-based model layer

Goal: support many providers without pretending they are all Ollama.

Recommended module layout in `crates/core`:

- `crates/core/src/llm/mod.rs`
- `crates/core/src/llm/types.rs`
- `crates/core/src/llm/traits.rs`
- `crates/core/src/llm/registry.rs`
- `crates/core/src/llm/providers/openai_compatible.rs`
- `crates/core/src/llm/providers/anthropic.rs`
- `crates/core/src/llm/providers/gemini.rs`
- `crates/core/src/llm/providers/ollama.rs`

Core types to add:

- `ModelCapability`
- `ModelProviderId`
- `ModelDescriptor`
- `InferenceTask`
- `StructuredOutputSchema`
- `ProviderAuth`

Expected behavior:

- the app asks for a capability, not a vendor-specific special case
- providers declare whether they support JSON mode, tools, streaming, embeddings, and reranking
- the UI receives a provider/model catalog from backend or core, not from hardcoded component logic alone

Immediate code shifts:

- move provider endpoint logic out of `crates/desktop/src/commands.rs`
- shrink `crates/desktop/src/state.rs` to persisted settings, not provider business rules
- make `test_llm_connection` a thin transport wrapper around the provider layer

## Workstream 3: Research orchestration in core

Goal: remove research logic from Tauri commands and make it reusable from desktop and web.

Recommended module layout:

- `crates/core/src/research/mod.rs`
- `crates/core/src/research/service.rs`
- `crates/core/src/research/types.rs`
- `crates/core/src/research/workspace.rs`

Move or refactor logic currently living in `crates/desktop/src/commands.rs`:

- `research_query`
- `deep_research`
- `defluff_article`
- provider-dependent synthesis helpers

Target behavior:

- desktop commands become thin adapters
- API routes can call the same research service
- web and desktop produce the same evidence objects and response shapes

## Workstream 4: Backend consolidation around `crates/api`

Goal: create one public backend for `api.veracity.life`.

Current state:

- `crates/server` holds Community Notes and search endpoints
- `crates/api` holds auth, subscriptions, and sync foundations

Recommended direction:

- keep `crates/api` as the canonical backend crate
- migrate search and Community Notes endpoints from `crates/server` into `crates/api`
- add hosted research endpoints in `crates/api`
- retire `crates/server` after parity is reached

Add backend routes for:

- provider catalog and model catalog
- research query and deep research
- defluff and claim extraction
- source fetch or ingest
- workspace sync and saved artifacts

This keeps `api.veracity.life` aligned with the auth and subscription ADR while avoiding two overlapping server products.

## Workstream 5: Shared client transport for desktop and web

Goal: ship one Svelte app across Tauri and the browser.

Short-term recommendation:

- keep the current UI in `crates/desktop/ui` to avoid churn
- add a transport abstraction in `crates/desktop/ui/src/lib/api.ts`
- support two clients: `tauri` and `http`

Medium-term recommendation:

- rename or relocate the shared frontend once the API contract settles so the path no longer implies desktop-only ownership

Frontend changes to prioritize:

- remove provider-specific hardcoded model behavior from `crates/desktop/ui/src/lib/components/SettingsModal.svelte`
- source model catalogs from backend or provider registry
- keep settings UX focused on mode selection: hosted, BYOK, local endpoint, offline pack
- ensure article detail rendering uses extracted content consistently before and after web transport changes

## Workstream 6: Optional offline packs

Goal: support lightweight local capability without shipping a heavy general model.

Recommended offline tasks:

- embeddings for clustering and retrieval
- reranking
- lightweight source classification
- weak-rhetoric or hearsay assistance

Recommended packaging strategy:

- do not bundle large model weights directly into the initial installer
- ship downloadable offline packs on first use
- keep pack metadata versioned so desktop can update without full app releases

Technology direction:

- desktop offline packs: ONNX Runtime, Candle, or another Rust-friendly small-model path
- browser-local inference: optional later, never the primary production path

## Phased Execution Order

### Phase 1: Stop the Ollama dependency from blocking core flows

- make extraction deterministic first
- keep Ollama as an optional provider only
- make non-Ollama settings honest instead of passthrough placeholders

### Phase 2: Introduce the provider layer

- add provider capabilities in `veracity-core`
- move connection test and model listing into shared services
- support OpenAI-compatible, Anthropic, Gemini, and Ollama first

### Phase 3: Move research orchestration out of desktop commands

- create `research` services in `veracity-core`
- keep Tauri commands as transport wrappers

### Phase 4: Consolidate backend APIs

- migrate `crates/server` routes into `crates/api`
- expose research, search, Community Notes, and provider catalog endpoints

### Phase 5: Launch the web client

- make the Svelte app speak HTTP
- deploy to `veracity.life`
- route API traffic to `api.veracity.life`

### Phase 6: Add offline packs

- ship optional embeddings and reranking packs for desktop
- evaluate whether small local classification models add enough value to keep

## Concrete First Changes

Start here before adding new model providers:

1. Refactor `crates/desktop/src/commands.rs` so `defluff_article` no longer depends on Ollama for baseline article cleanup.
2. Create a shared provider registry in `crates/core` and make the desktop settings flow consume it.
3. Add a frontend transport layer in `crates/desktop/ui/src/lib/api.ts` for Tauri vs HTTP.
4. Move search and Community Notes into `crates/api` so the public backend begins to look like the final product.
5. Fix the blank article detail rendering bug before large UI transport refactors, so desktop and web do not inherit a broken reader surface.

## Deployment Shape

Recommended defaults:

- `veracity.life`: primary product site and web app
- `api.veracity.life`: authenticated API for research, sync, providers, and billing-aware features
- `vcn.veracity.life`: optional internal Community Notes service only if it still needs independent scaling or deployment

## Success Criteria

The migration is working when:

- article extraction works without any model runtime installed
- provider choice actually changes the backend used for synthesis
- desktop and web share the same research response schema
- a new hosted provider can be added without editing desktop UI branching logic
- local mode is optional, explicit, and task-scoped rather than pretending to be the universal path
