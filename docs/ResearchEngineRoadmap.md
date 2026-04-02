# Veracity Research Engine Roadmap

> Historical roadmap note
>
> This document predates the current canonical product spine and several later ADRs.
> Treat it as historical strategy context for research/investigation ambition, not as the current source of truth for product architecture or vocabulary.
>
> Current canonical planning lives in:
> - `docs/ProductCompletionRoadmap.md`
> - `docs/0016-canonical-product-spine.md`
> - `docs/0019-workspace-behavioral-types-and-engine-activation.md`
> - `docs/0020-canonical-workspace-data-model-and-evidence-contract.md`
> - `docs/0021-runtime-and-transport-parity-architecture.md`

## Goal

Evolve Veracity from a forensic news-analysis product into a general-purpose research engine with an evidence-first workflow.

This roadmap assumes:

- Veracity remains the core system,
- conversational UX is a major interface layer,
- and source quality plus provenance remain first-class concepts.

## V1 - Evidence-First Research Core

### Objective

Deliver a strong general research experience that already outperforms generic AI search on trust, clarity, and source handling.

### Core User Experience

- Ask a question in a chat-first workspace.
- Retrieve web and uploaded-document context.
- Stream an answer with citations.
- Show source list, evidence quality, and uncertainty.

### Must-Have Features

- conversational research interface
- streaming answer generation
- web search and page retrieval
- upload support for PDFs, text, and documents
- de-fluffing pipeline before synthesis
- primary source classification
- source credibility/provenance badges
- research history and saved sessions
- side panel for sources and evidence chain

### V1 Modes

- `Research`: standard sourced answers
- `Deep Research`: recursive retrieval and synthesis
- `De-Fluff`: extract factual assertions from noisy content
- `Primary Source`: prioritize origin documents and strongest available evidence

### Why V1 Wins

- immediately differentiates from generic AI search
- expands beyond news without losing Veracity's identity
- creates a reusable intelligence layer for later features

## V2 - Comparative Intelligence

### Objective

Help users understand disagreement, framing, and evidence asymmetry.

### Must-Have Features

- narrative clustering for any topic
- compare perspectives side-by-side
- raw facts vs. interpretation split view
- missing-evidence detection
- claim extraction into structured records
- evidence map visualization
- follow-up suggestion engine oriented around research gaps

### V2 Modes

- `Compare Narratives`
- `Evidence Map`
- `Claim View`

### Why V2 Matters

- turns retrieval into analysis
- makes the product useful for policy, law, academia, markets, and due diligence
- creates a stronger moat than chat UX alone

## V3 - Research Operating System

### Objective

Turn Veracity into a persistent research environment for individuals and teams.

### Must-Have Features

- reusable knowledge spaces / topic workspaces
- saved corpora that combine web, uploads, and curated sources
- team collaboration and shared investigations
- exportable dossiers and audit trails
- browser extension for page-level analysis
- API access for external workflows
- enterprise controls for self-hosted or private deployments

### Advanced Features

- video and media forensics
- community notes or crowd annotation layer
- source monitoring and change detection
- watchlists for topics, domains, people, and claims
- scheduled research briefs

## Feature Prioritization Framework

Prioritize features that improve one or more of these levers:

- source quality
- information clarity
- research depth
- comparative understanding
- reusable knowledge

Avoid features that are only cosmetic unless they directly improve workflow speed or trust.

## What to Borrow From Perplexica

### Copy

- chat-first entry point
- responsive streaming UX
- approachable citation display
- settings ergonomics
- discover-style browsing surface

### Adapt

- search modes -> research modes
- widgets -> evidence panels and trust panels
- history -> investigation workspace model

### Avoid

- becoming just another answer engine
- shallow citation dumping without evidence ranking
- tying the product identity to a generic chat shell

## Success Metrics

### V1

- users reach cited answers faster than with baseline search
- lower irrelevant context volume per answer
- higher rate of primary-source inclusion

### V2

- users inspect multiple frames before concluding
- more follow-up questions come from evidence gaps, not confusion
- evidence-map usage becomes a differentiating workflow

### V3

- repeated workspace usage
- team adoption
- export and API usage for professional research workflows

## Recommended Sequencing

1. build the evidence-first chat workspace
2. make de-fluffing and provenance mandatory in the pipeline
3. add compare-mode and evidence maps
4. add persistent workspaces and collaboration
5. expand into extension, API, and enterprise surfaces
