# Veracity Research Engine UI Information Architecture

## Goal

Define the primary information architecture for a Veracity-native research experience.

This should feel as approachable as modern AI search while staying optimized for evidence-heavy workflows.

## IA Principles

### 1. Research Is a Workspace

The default mental model should be an investigation workspace, not a disposable chat thread.

### 2. Evidence Must Stay Visible

Users should never have to dig far to inspect sources, claims, provenance, or uncertainty.

### 3. Answer and Inspection Should Coexist

The product should support fast answers without hiding the research process.

### 4. Structure Beats Clutter

Use progressive disclosure, but keep the major research artifacts one click away.

## Top-Level Navigation

### Primary Nav

- `Research`
- `Workspaces`
- `Discover`
- `Sources`
- `Library`
- `Exports`
- `Settings`

### Purpose of Each Area

**Research**

- start new investigations
- continue active sessions
- access mode switching

**Workspaces**

- persistent research spaces by topic or project
- saved sessions, annotations, and source sets

**Discover**

- topic monitoring, emerging developments, and suggested investigations

**Sources**

- source explorer, domain watchlists, saved source lists, direct URL intake

**Library**

- uploaded files, saved documents, extracted claims, saved evidence artifacts

**Exports**

- dossiers, briefs, claim tables, JSON/PDF output

## Primary Layout

```text
┌─────────────────────────────────────────────────────────────────────┐
│ Top bar: workspace selector | mode | search | source scope | user │
├───────────────┬────────────────────────────────────┬───────────────┤
│ Left rail     │ Center canvas                      │ Right rail    │
│               │                                    │               │
│ Workspaces    │ Research thread / answer stream    │ Sources       │
│ Sessions      │ Question composer                  │ Evidence chain │
│ Watchlists    │ Claim cards / synthesis            │ Trust signals  │
│ Source sets   │ Inline follow-ups                  │ Compare panel  │
│ Library       │                                    │ Notes          │
└───────────────┴────────────────────────────────────┴───────────────┘
```

## Key Surfaces

### 1. Research Workspace

**Purpose:** Main operating surface for asking, inspecting, and refining research.

**Center canvas contains**

- question composer
- streamed synthesis
- inline citation anchors
- mode-specific panels in the response
- follow-up prompts based on evidence gaps

**Right rail contains**

- source list ranked by evidence strength
- evidence chain inspector
- trust and provenance badges
- de-fluff summary
- compare-mode toggle when disagreement exists

### 2. Workspace Library

**Purpose:** Persistent home for saved investigations.

**Contains**

- workspace cards by topic/project
- recent sessions
- saved source sets
- bookmarks and annotations
- brief/export status

### 3. Source Explorer

**Purpose:** Inspect, filter, and manage source material independently of chat.

**Contains**

- source search
- filters by type, provenance, freshness, and confidence
- domain/source metadata
- save-to-workspace controls

### 4. Claim Table

**Purpose:** Structured view of extracted assertions.

**Contains**

- subject / predicate / object fields
- source and evidence links
- confidence / provenance score
- hearsay flags
- compare status across sources

### 5. Compare Narratives

**Purpose:** Show competing interpretations side-by-side.

**Contains**

- narrative clusters
- dominant framing summary
- supporting evidence counts
- missing evidence warnings
- overlap vs. conflict view

### 6. Evidence Chain Inspector

**Purpose:** Drill into source lineage for a specific claim.

**Contains**

- claim header
- chain graph or list view
- artifact classification
- circular citation warnings
- export/share actions

## Research Modes in the UI

### `Research`

Default mode for broad questions and fast sourced synthesis.

### `Deep Research`

Longer-running mode with recursive source tracing.

### `De-Fluff`

Focused mode for cleaning and extracting factual assertions from a source.

### `Primary Source`

Focused mode for strongest-source discovery.

### `Compare Narratives`

Focused mode for contested or polarized topics.

### `Corpus`

Research over user uploads, saved sources, and web material together.

## Core Objects the UI Must Expose

- `Session`
- `Workspace`
- `Source`
- `Claim`
- `Evidence Chain`
- `Narrative Cluster`
- `Annotation`
- `Export`

Each of these should be directly navigable rather than buried inside chat output.

## Screen Relationships

```text
Home
  -> Research Workspace
  -> Workspaces
  -> Discover

Research Workspace
  -> Source Explorer
  -> Claim Table
  -> Evidence Chain Inspector
  -> Compare Narratives
  -> Export Center

Workspaces
  -> specific Workspace
  -> saved Sessions
  -> saved Source Sets

Library
  -> uploads
  -> saved Sources
  -> saved Claims
```

## Interaction Guidance

### Show Process Without Overwhelming

- stream progress in plain language
- reveal deeper research state on demand
- keep the default answer concise

### Keep Source Quality Legible

- use visible provenance badges
- rank sources by evidence strength, not just recency or search order
- clearly mark weak sourcing and hearsay

### Design for Iteration

- every answer should make it easy to narrow, compare, save, or export

## What to Borrow From Perplexica-Like UX

- low-friction query input
- smooth streaming results
- source-aware answer presentation
- strong history and settings ergonomics

## What to Avoid

- flattening all research into a generic chat transcript
- hiding sources behind expandable footnotes only
- over-indexing on speed when source quality is weak
- presenting unsupported synthesis with false confidence
