# Veracity Research Engine Architecture

## Architectural Direction

Veracity should be architected as a general research system with news analysis as one domain, not the domain.

The system should combine:

- a conversational research interface,
- a source-aware retrieval pipeline,
- a decluttering and provenance layer,
- and a structured evidence store.

## Product Architecture Summary

```text
User Question
  -> Query Planning
  -> Retrieval
  -> Content Cleaning
  -> Claim Extraction
  -> Provenance Tracing
  -> Comparative Analysis
  -> Evidence-Weighted Synthesis
  -> Workspace Rendering
```

## Major System Layers

### 1. Experience Layer

Primary interfaces:

- desktop app
- future web app
- browser extension
- API consumers

Recommended workspace layout:

- left rail: workspaces, saved topics, history, source sets
- center: conversational research canvas
- right rail: sources, evidence chain, trust signals, compare views

### 2. Orchestration Layer

Responsibilities:

- interpret user intent
- select research mode
- route to retrieval and analysis modules
- maintain streaming state
- manage follow-up questions and session continuity

Suggested modes:

- `Research`
- `Deep Research`
- `De-Fluff`
- `Primary Source`
- `Compare Narratives`
- `Corpus`

### 3. Retrieval Layer

Sources should include:

- general web search
- direct URL ingestion
- academic sources
- forums and discussions
- user uploads
- subscription feeds
- watched domains and curated source lists

Responsibilities:

- gather candidate material
- normalize formats
- deduplicate near-identical pages
- score documents for relevance and likely evidence quality

### 4. Cleaning and Structuring Layer

This is the core Veracity differentiator.

Responsibilities:

- strip boilerplate, SEO filler, and rhetorical framing
- identify emotionally loaded or weakly sourced language
- extract factual assertions
- classify content into primary, secondary, and tertiary artifacts
- score provenance strength and information density

Outputs:

- cleaned content blocks
- structured claims
- confidence or provenance scores
- weak-sourcing flags

### 5. Provenance Layer

Responsibilities:

- trace claims to strongest available sources
- follow citation chains recursively
- build evidence paths
- detect circular sourcing and repeated hearsay
- identify missing primary support

Outputs:

- evidence chains
- source hierarchy
- provenance badges
- uncertainty annotations

### 6. Comparative Intelligence Layer

Responsibilities:

- cluster results by framing or interpretation
- compare evidence pools across narratives
- surface disagreements, omissions, and unsupported assertions
- highlight where multiple sources derive from the same root claim

Outputs:

- narrative groups
- compare panels
- evidence gap markers
- consensus vs. divergence indicators

### 7. Synthesis Layer

Responsibilities:

- generate concise answers backed by evidence
- explain why certain sources are trusted more than others
- expose uncertainty and disputed points clearly
- produce different output shapes: summary, dossier, claim table, timeline

Rules:

- never treat all sources as equal
- separate established facts from interpretation
- preserve visibility into source chains

### 8. Knowledge and Storage Layer

Persistent storage should support:

- sessions and workspaces
- saved sources and source sets
- documents and embeddings
- structured claims
- evidence chains
- narrative clusters
- annotations and exports

This layer should be reusable across desktop, web, and API surfaces.

## Suggested Internal Data Model

Core entities:

- `ResearchSession`
- `Workspace`
- `SourceDocument`
- `Claim`
- `EvidenceChain`
- `NarrativeCluster`
- `Annotation`
- `SynthesisArtifact`

Important relationships:

- a session can query many source documents
- a source document can support many claims
- a claim can map to one or more evidence chains
- multiple claims can belong to a narrative cluster
- a synthesis artifact should retain links back to claims and sources

## Research Pipeline Detail

### Step 1: Query Planning

Interpret the user's question and decide:

- what sources to search,
- whether recursive tracing is needed,
- whether compare-mode is appropriate,
- and what output shape is best.

### Step 2: Retrieval

Collect a broad candidate set but keep it cheap and fast initially.

### Step 3: De-Cluttering

Reduce each candidate document before deeper analysis.

This is where Veracity prevents:

- token waste,
- noisy summarization,
- and false confidence derived from polished nonsense.

### Step 4: Claim and Evidence Extraction

Turn messy text into structured research objects.

### Step 5: Provenance Resolution

Find the strongest available source behind each major assertion.

### Step 6: Comparative Analysis

Show whether the evidence converges or diverges across sources.

### Step 7: Synthesis

Generate a final response that is short by default, but expandable into deeper evidence views.

## UI Patterns to Borrow From Perplexica

### Borrow

- conversational starting point
- live streaming progress
- clear source cards
- low-friction history and settings

### Reinterpret

- citations -> evidence-ranked source cards
- widgets -> structured research panels
- discover page -> topic intelligence and watchlists

### Do Not Copy Blindly

- generic answer-first UX that hides process
- flat source lists with no provenance ranking
- interaction patterns that collapse all research into a single chat bubble

## Recommended Build Strategy

### Keep Veracity as the Core

Do not make the product dependent on another app's architecture.

Use external inspiration for UX, but keep:

- retrieval,
- structuring,
- provenance,
- and synthesis

inside Veracity's own architecture.

### Build a New Frontend Surface

The ideal product is not a fork of Perplexica.

It is a Veracity-native interface that feels as approachable as modern AI search while remaining optimized for serious research.

## Architecture Decision Heuristic

When deciding whether to add a feature, ask:

1. Does it improve evidence quality?
2. Does it reduce noise?
3. Does it help users inspect reasoning and provenance?
4. Does it generalize beyond news into broader research?
5. Does it strengthen the product's core moat?

If the answer is no to most of these, it is likely a secondary feature, not a core one.
