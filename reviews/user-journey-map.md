# Veracity — User Journey & Path Map

> Generated 2026-03-29 from codebase analysis + product vision

---

## The Three Tiers

These are **three distinct product tiers**, NOT a linear pipeline. A user does not "escalate" from one to the next. They are independent entry points with different purposes.

### Tier 1: Inquiry (Standalone)

Single-focus search. Exactly what Perplexity does. Ask a question, get an answer with sources. No graph, no focus, no persistence beyond conversation history.

```
┌─────────┐
│ Inquiry │ → Answer + Sources
└─────────┘
```

### Tier 2: Research Focus

A Research Focus is a **topic container**. It has a Knowledge Map/Graph that is **static** — the user enriches it through discussion and interaction over time. Multiple inquiries can feed into a single Research Focus.

```
┌─────────┐
│ Inquiry │──┐
└─────────┘  │    ┌─────────────────────┐
             ├───→│   Research Focus     │
┌─────────┐  │    │   Knowledge Map/     │  Static graph.
│ Inquiry │──┘    │   Graph              │  User enriches through
└─────────┘       └─────────────────────┘  discussion over time.

Can have a single long chat or multiple
chats associated with a Research Focus.
```

### Tier 3: Investigation Focus

An Investigation Focus also has a Knowledge Map/Graph, but it is an **evolving, living organism**. It enriches itself autonomously via the Researcher Engine, which pulls new information from the web. User discussion AND engine activity both feed the graph.

```
┌─────────┐
│ Inquiry │──┐
└─────────┘  │    ┌─────────────────────┐       ┌────────────┐
             ├───→│  Investigation Focus │◄─────→│  Living    │
┌─────────┐  │    │  Knowledge Map/      │       │  Organism  │
│ Inquiry │──┘    │  Graph               │       └────────────┘
└─────────┘       └─────────────────────┘              ▲
                           ▲                           │
                           │      Researcher Engine    │
                           └───────────────────────────┘

Evolving graph that constantly enriches itself
by user discussion about the Investigation focus
as well as new information from the web.
```

### Key Distinctions

| | Inquiry | Research Focus | Investigation Focus |
|---|---|---|---|
| **KG** | None | Static, user-curated | Evolving, engine-driven |
| **Inquiries** | Standalone (1) | Many → 1 focus | Many → 1 focus |
| **Enrichment** | N/A | User interaction only | User + Researcher Engine + web |
| **Analogy** | Perplexity search | Scholar's notebook | Living investigation board |

---

## Navigation Architecture

**No URL router.** Pure state-driven SPA — `App.svelte` holds `currentView` state, Sidebar buttons trigger `onSwitchView('view')`. Research mode persisted to localStorage.

```
App.svelte (root)
├── Sidebar (icon rail — left edge)
│   ├── research (default)
│   ├── library
│   ├── monitor
│   ├── sources
│   ├── discover
│   ├── exports
│   └── settings (modal)
└── Content Area (right)
    └── Renders component for currentView
```

---

## User Journeys

### Journey 1: Standalone Inquiry

**Entry:** App opens → `research` view (default) → InvestigationWorkspace → InquiryView

```
[Sidebar: Research] → InvestigationWorkspace
  ├── investigation/Sidebar (left panel)
  │   ├── "New Inquiry" button
  │   ├── Inquiry list (time-grouped: Today, Yesterday, Past Week, Older)
  │   ├── Research focuses list
  │   └── Investigation focuses list
  └── Main content area
      └── selectedType = 'inquiry' → InquiryView
          ├── Message history (QueryBubble, ResultMessage, ErrorMessage)
          ├── InlineProgress (streaming status)
          └── InquiryInput (bottom bar: query + depth selector)
```

**Flow:**
1. User types question in `InquiryInput`
2. Selects depth (quick / standard / deep)
3. Submits → `inquiryStore.enqueue()` → SSE stream begins
4. Progressive results appear: sources found → streaming text → complete response
5. Inquiry saved to conversation history (localStorage)
6. Inquiry remains standalone unless user explicitly associates it with a Focus

---

### Journey 2: Research Focus

**Entry:** Create new Research Focus from sidebar, or associate existing inquiry(ies) with a new/existing Research Focus

```
InvestigationWorkspace
  └── selectedType = 'research' → ResearchWorkspaceView
      ├── Associated inquiries (chat threads feeding this focus)
      ├── Knowledge Map/Graph (static, user-curated)
      ├── Evidence panel
      └── Theory manager
```

**Flow:**
1. User creates a Research Focus (title + focus statement)
2. Associates one or more inquiry chats with it
3. Each inquiry conversation enriches the Knowledge Graph through user discussion
4. User manually curates the graph — adding, connecting, refining nodes
5. Graph grows through user interaction, NOT autonomously

---

### Journey 3: Investigation Focus

**Entry:** Create new Investigation Focus from sidebar, or associate existing inquiry(ies) with a new/existing Investigation Focus

```
InvestigationWorkspace
  └── selectedType = 'investigation' → InvestigationFocusView
      ├── KnowledgeGraphCanvas (center — interactive node/edge graph)
      │   ├── Nodes: entity, concept, claim, source, event
      │   ├── Edges: relationship types with confidence scores
      │   └── Provenance: inquiry | engine | user
      ├── Right panel (tabbed):
      │   ├── ActivityFeed tab
      │   └── InspectorPanel tab (selected node details)
      ├── HypothesisPanel
      │   └── Hypotheses: active → confirmed | refuted | abandoned
      ├── FocusTimelineView
      ├── MatrixView
      └── EntityProposalModal
```

**Flow:**
1. User creates an Investigation Focus (title + focus statement)
2. Associates one or more inquiry chats with it
3. Researcher Engine activates — autonomously pulls new information from the web
4. KG evolves as a living organism: user discussion + engine discoveries both enrich it
5. Hypothesis panel tracks working theories with confidence
6. Timeline and matrix views for temporal and cross-reference analysis

---

### Journey 4: Workspace Organization

**Entry:** Sidebar → `library`

```
[Sidebar: Library] → WorkspaceLibrary
  └── Grid of workspace cards
      └── Click card → WorkspaceDetail
          ├── Tab: Summary
          ├── Tab: Sources
          ├── Tab: Notes
          └── Tab: Monitor
```

---

### Journey 5: Feed Monitoring

**Entry:** Sidebar → `monitor`

```
[Sidebar: Monitor] → MonitorPage
  └── Live updates across all workspaces/focuses
      ├── Update cards with context
      └── Acknowledge button per update
```

---

### Journey 6: Source Discovery & Management

**Entry:** Sidebar → `sources` or `discover`

```
[Sidebar: Sources] → Sourcebook (inline in App.svelte)
  └── Feed subscription registry

[Sidebar: Discover] → FeedDiscovery
  └── Find new sources via web search or catalog
```

---

### Journey 7: Article Analysis

**Triggered from:** Feed items, source links, manual article entry

```
Article interactions (within any view):
  ├── defluff_article → Strip noise, extract core content
  ├── extract_facts → Pull factual claims
  ├── sentiment_analysis → Tone/bias detection
  ├── trace_provenance → Source chain analysis
  ├── credibility_score → Source reliability rating
  └── community_notes → External fact-check lookup
```

---

## State & Data Model

### Core Entities

| Entity | Store | Persistence | Key Fields |
|--------|-------|-------------|------------|
| Inquiry | `inquiryStore` | localStorage | messages[], queue, focusId (optional) |
| Focus | `focusStore` | localStorage + API | type (research/investigation), statement, KG nodes/edges |
| Workspace | `workspaceStore` | localStorage | type, knowledgeGraph, workingModel, engineStatus |
| Auth | `authStore` | localStorage | JWT session (UI-only in desktop) |

### Inquiry ↔ Focus Relationship

```
Inquiry (standalone)          — no focusId, lives alone
Inquiry (associated)          — has focusId, feeds into a Focus
Focus (research)              — 1..N inquiries, static KG
Focus (investigation)         — 1..N inquiries, evolving KG + engine
```

### Knowledge Graph (per Focus)

```
KgNode
  ├── label, node_type (entity|concept|claim|source|event)
  ├── confidence_score (0-1)
  └── provenance_type (inquiry|engine|user)

KgEdge
  ├── from → to (node IDs)
  ├── relationship_type
  └── confidence_score (0-1)

Hypothesis (Investigation only)
  ├── statement
  ├── status (active|confirmed|refuted|abandoned)
  ├── confidence (0-1)
  └── evidence links
```

### Backend (Tauri Commands — 56 total)

| Category | Count | Key Commands |
|----------|-------|-------------|
| Feed & Subscriptions | 5 | fetch_feed, subscribe, unsubscribe |
| Articles | 9 | save, get, search, metadata |
| Topics | 3 | create, list, assign |
| Discovery | 7 | search_web, auto_discover, feed_catalog |
| Analysis/LLM | 4 | defluff, sentiment, extract_facts |
| Provenance | 2 | trace_sources, credibility_score |
| Community Notes | 2 | query_factchecks |
| Media Forensics | 6 | extract_metadata, timeline_mismatch, yt-dlp |
| Narrative | 1 | heuristic_clustering |
| Settings | 8 | LLM config, Searxng config |
| Read State | 4 | mark_read, mark_unread |
| Workspaces | 4 | create, get, update, delete |
| OAuth | 1 | loopback_auth |

### External Services

- **Ollama/LLM** — configurable endpoint for all AI analysis
- **Searxng** — meta-search for web discovery
- **Community Notes API** — fact-check database
- **yt-dlp** — video metadata extraction

---

## Multi-Agent Researcher Engine (Investigation Focus only)

5-role hierarchy:
- **Chief** — orchestration
- **Assistant** — task delegation
- **Junior** — source-level research (fast model)
- **Synthesizer** — evidence synthesis
- **Critic** — quality review

Two-tier model config: `FAST_MODEL` (juniors) + `STRONG_MODEL` (thinking agents).

This engine is what makes Investigation Focus a "living organism" — it runs autonomously, discovers new information, and enriches the KG without user prompting.

---

## Modal / Overlay Views

| Trigger | Component | Purpose |
|---------|-----------|---------|
| Settings icon | SettingsModal | LLM config, Searxng config, preferences |
| Auth required | LoginModal | OAuth login flow |
| Mobile hamburger | Mobile Menu | Responsive nav (if mobile) |
| Entity proposal | EntityProposalModal | Add new KG entities from Investigation view |
