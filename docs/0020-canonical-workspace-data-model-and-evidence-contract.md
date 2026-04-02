# ADR-0020: Canonical workspace data model and evidence contract

- **Status:** Accepted
- **Date:** 2026-04-02
- **Deciders:** Core team
- **Technical Story:** Make evidence-centered workspaces implementable across service, API, desktop, and engine layers
- **Supersedes:** None
- **Superseded by:** None

## Context

The current core workspace model supports only lightweight durable state:

- workspace metadata,
- attached source URLs,
- notes.

That is not enough for the V1 product promise. The launch-critical workflow requires:

- links and uploaded artifacts,
- evidence that can be saved from promotion and monitoring flows,
- generated findings that point back to source origin,
- workspace-scoped raw, extracted, and synthesized material,
- interoperability with the existing Python investigation engine and its Cognee DataPoint model.

Without a canonical workspace evidence contract, Blocks 2, 3, and 4 would each invent different persistence and UI structures.

## Decision

Define a workspace-scoped durable evidence model with four tiers and a projection boundary between canonical workspace state and engine-specific graph memory.

### 1. Workspace is the canonical user-facing container

All durable evidence shown to the user belongs to a workspace, regardless of whether it originated from:

- a Workbench promotion,
- direct user upload,
- manual note taking,
- deterministic extraction,
- the Python investigation engine.

### 2. Evidence is organized into four durable tiers

#### Tier A: Artifacts

User-attached or imported durable items.

V1 artifact types:

- `link`
- `note`
- `document`
- `audio`
- `video`

Each artifact records origin metadata, owner workspace, timestamps, and storage location metadata.

#### Tier B: Source records

Normalized source entries derived from artifacts or discovered externally.

These store canonical URL and source metadata such as title, author, published time, fetch status, and provenance indicators.

#### Tier C: Extracted evidence units

Deterministic or model-assisted extracted content tied back to an artifact or source record.

Examples:

- cleaned article text,
- excerpts,
- extracted claims,
- entities,
- timeline events,
- evidence links.

#### Tier D: Synthesized workspace outputs

Workspace-level synthesized state that users read and act on.

Examples:

- summaries,
- findings,
- working theories,
- monitor update interpretations,
- analysis cards.

Every synthesized output must carry references back to the extracted evidence and/or source records it depends on.

### 3. Raw, extracted, and synthesized content are distinct

The canonical contract must preserve separation between:

- raw artifact/source payload,
- extracted/normalized evidence,
- synthesized workspace outputs.

The system may derive one from another, but it may not collapse them into a single opaque blob.

### 4. Cognee/DataPoint interoperability model

The Python engine's Cognee DataPoints remain the engine-side memory and graph representation for investigation-oriented workflows.

Canonical workspace state is the cross-platform contract.

The relationship is:

- Cognee/DataPoints are an implementation backing store for investigation behavior,
- workspace evidence/views are the canonical product-facing model,
- service/API layers expose workspace projections rather than raw Cognee internals,
- engine outputs promoted into user-visible durable state must be projected into the canonical workspace evidence contract.

This avoids forcing desktop/web/workspace contracts to mirror engine internals one-to-one.

### 5. V1 storage policy

V1 must support a storage abstraction that works for both desktop and web:

- desktop may use local filesystem or equivalent local-managed storage,
- web/server may use managed object storage or equivalent backend file storage,
- artifact records store only stable references/metadata, not deployment-specific assumptions.

### 6. Required user-visible sections

The workspace contract must support at minimum these durable sections:

- `Summary`
- `Analysis`
- `Sources`
- `Evidence`

These sections are projections over the canonical workspace evidence model, not bespoke unrelated stores.

### 7. Re-entry metadata

Workspace and monitor flows require explicit re-entry state, including:

- `last_reviewed_at`
- timestamps on evidence/output creation and update
- monitor update linkage to affected evidence or summary state where available

## Consequences

### Positive

- Blocks 2, 3, and 4 now share one evidence model.
- Engine integration can be explicit without leaking raw engine internals into every client.
- File uploads, provenance, and monitor-save flows gain a stable contract.

### Negative

- Workspace persistence and API models must grow materially.
- Existing article-scoped evidence-chain code and engine memory models need reconciliation work.

### Follow-on requirements

- Add a promotion contract that can seed workspace artifacts, sources, extracted evidence, and synthesized outputs.
- Add storage/repository support for artifacts and re-entry metadata.
- Add an engine integration contract that maps engine outputs into workspace projections.
