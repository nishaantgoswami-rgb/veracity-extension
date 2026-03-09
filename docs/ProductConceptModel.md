# Veracity Product Concept Model

## Canonical Model

Veracity is organized around temporary thinking, durable work, and ongoing updates.

### Workbench

Workbench is the live exploratory surface.

Properties:

- Starts the user in action immediately
- Supports search, conversation, comparison, and rough synthesis
- Allows normal exploratory work with no requirement to save
- Can produce outputs that are later promoted into a workspace

### Workspace

Workspace is the canonical durable object.

A workspace can represent:

- an investigation
- a study topic
- a legal matter
- a dossier
- a casefile

Properties:

- Stores curated evidence and context
- Collects uploads and web material
- Preserves summaries, analysis, and sources
- Can be monitored over time if needed
- Acts as the long-term container for evolving knowledge

### Monitor

Monitor is the update layer.

Properties:

- Not all workspaces need monitoring
- Monitoring is enabled only for workspaces that benefit from live updates
- Supports current-affairs tracking, ongoing investigations, and active topics
- Should surface meaningful developments rather than a generic article stream

### Engine

Engine is the system intelligence layer.

Capabilities include:

- retrieval
- source analysis
- summarization
- synthesis
- comparison
- update detection
- forensic analysis

Engine is not a top-level user destination.

## Supporting Objects

### Session

A temporary working thread inside the workbench.

- May include search, prompts, comparisons, and rough findings
- May remain ephemeral
- May be promoted into a workspace

### Artifact

A user- or system-supplied item attached to a workspace.

Examples:

- documents
- PDFs
- notes
- web pages
- links
- screenshots
- audio
- video

Artifacts are evidence inputs, not just attachments.

### Source

A source is an origin of information.

Examples:

- websites
- publications
- premium outlets
- feeds
- uploaded materials
- audio/video recordings

Sources should be traceable and attributable.

### Finding

A synthesized or extracted unit of meaning produced through the workflow.

Examples:

- summary
- claim
- contradiction
- lead
- note
- hypothesis

## Relationship Model

- Workbench contains temporary sessions
- Sessions can produce findings
- Findings can be promoted into a workspace
- Workspaces contain artifacts, sources, findings, and structured views
- Workspaces may opt into monitoring
- Monitor reports developments back to the user and into the relevant workspace
- Engine powers all stages but stays behind the scenes

## Workspace Structure

Every workspace should be capable of exposing these views:

- Summary
- Analysis
- Sources
- Evidence

Likely later additions:

- Timeline
- Claims
- Media Forensics
- Exports

## Naming Decision

Use `Workspace` as the system-level noun.

Reasoning:

- broad enough for students, researchers, lawyers, and investigators
- avoids forcing everyone into the word `casefile`
- still allows template-specific language where appropriate

Recommended template labels:

- Investigation
- Study
- Matter
- Dossier
- Casefile

## Design Implications

- Top-level navigation should be mode-based, not feed-based
- Workbench should be the default home
- Monitor should be ambient and persistent across the app
- Workspace should be the durable center of gravity
- Source management should support workspaces, not dominate the product hierarchy
