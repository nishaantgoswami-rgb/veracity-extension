# Veracity Research Engine Epics

## Purpose

Translate the research-engine direction into concrete product epics, core workflows, and initial screen inventory.

## Product Outcome

Build a research system that helps users:

- ask broad or precise questions,
- gather material from multiple source types,
- de-clutter and structure that material,
- trace claims to stronger evidence,
- compare competing interpretations,
- and preserve the work in reusable research spaces.

## V1 Epics

### Epic 1: Conversational Research Workspace

**Goal:** Make research approachable with a fast, modern, chat-first entry point.

**Core capabilities**

- ask questions in natural language
- stream answers with inline source awareness
- preserve session history
- support follow-up questions and narrowing
- switch research modes without leaving the workspace

**Key screens**

- home / new research
- research workspace
- session history

### Epic 2: Source Retrieval and Intake

**Goal:** Let users bring in relevant material from the web and their own files.

**Core capabilities**

- general web search
- direct URL analysis
- academic/document source retrieval
- file upload and corpus attachment
- saved source sets and watched domains

**Key screens**

- source picker
- upload manager
- source set manager

### Epic 3: De-Fluff and Claim Extraction

**Goal:** Reduce noise before synthesis and expose the factual core of content.

**Core capabilities**

- clean noisy pages before downstream analysis
- extract claims into structured records
- highlight rhetoric, weak sourcing, and uncertainty
- split "raw facts" from "interpretation"

**Key screens**

- de-fluff result panel
- claim table view
- source annotation panel

### Epic 4: Provenance and Evidence Chains

**Goal:** Show where important statements come from and how strong the evidence is.

**Core capabilities**

- trace claims recursively to stronger sources
- classify primary, secondary, and tertiary artifacts
- detect circular citation and hearsay
- show provenance score and evidence path

**Key screens**

- evidence chain panel
- source detail screen
- provenance inspector

### Epic 5: Comparative Analysis

**Goal:** Help users understand disagreement rather than flattening it.

**Core capabilities**

- cluster perspectives by framing
- compare evidence pools side-by-side
- identify missing support
- surface consensus vs. divergence

**Key screens**

- compare narratives view
- evidence map
- claim conflict view

### Epic 6: Research Memory and Reuse

**Goal:** Turn one-off searches into lasting research assets.

**Core capabilities**

- saved workspaces
- reusable corpora
- annotations and bookmarks
- exports for dossiers and sharing
- research briefs and summaries

**Key screens**

- workspace library
- saved investigations
- export center

## V2 Epics

### Epic 7: Topic Intelligence and Monitoring

- watchlists for topics, domains, claims, and people
- source change detection
- scheduled research briefs
- discover surface for emerging developments

### Epic 8: Browser and Contextual Analysis

- extension for page-level analysis
- one-click provenance lookup
- credibility and evidence overlays

### Epic 9: Team Research

- shared workspaces
- shared annotations
- review workflows
- evidence handoff and audit trail

## V3 Epics

### Epic 10: Professional and Enterprise Research Infrastructure

- API access
- private deployments
- enterprise auth and permissions
- external knowledge integrations
- structured exports for compliance and reporting

## Primary Screen Inventory

### Core Screens

- `Home / New Research`
- `Research Workspace`
- `Source Explorer`
- `Evidence Chain Inspector`
- `Compare Narratives`
- `Claim Table`
- `Workspace Library`
- `Settings / Models / Sources`

### Supporting Screens

- `Upload Manager`
- `Saved Source Sets`
- `Topic Watchlists`
- `Export Center`
- `Research Brief View`

## Screen Prioritization

### Must Build First

1. `Research Workspace`
2. `Source Explorer`
3. `Evidence Chain Inspector`
4. `Claim Table`
5. `Workspace Library`

### Build Next

1. `Compare Narratives`
2. `Upload Manager`
3. `Saved Source Sets`
4. `Export Center`

## Representative User Flows

### Flow A: General Topic Research

1. User asks a research question.
2. System retrieves and cleans sources.
3. User inspects answer and source quality.
4. User opens evidence chain for a claim.
5. User saves findings into a workspace.

### Flow B: Verify a Specific Claim

1. User pastes a URL or quote.
2. System de-fluffs and extracts claims.
3. System traces each major assertion to evidence.
4. User sees hearsay flags and provenance score.
5. User exports the evidence trail.

### Flow C: Compare Interpretations

1. User asks about a disputed topic.
2. System clusters results by framing.
3. User compares evidence density per narrative.
4. User identifies unsupported or recycled claims.

## Product Heuristics

When deciding whether an epic belongs in the core product, ask:

- does it improve source quality?
- does it reduce noise?
- does it expose provenance?
- does it help users compare interpretations?
- does it make research reusable?

If not, it is likely secondary.
