# Feature Spec: Provenance Explorer

> **Priority:** #1 of 3 differentiator features
> **Status:** Spec Draft
> **Date:** 2026-04-04
> **Related beads:** Veracity-0ww5.7 (Provenance chain display), Veracity-0ww5.4 (Source Tracing)

---

## 1. Why This Feature Exists

ChatGPT and Claude research show you citations — flat links to sources. They never answer: *"Where did this claim actually originate?"*

The Provenance Explorer answers that question visually. Click any claim, see a DAG
tracing it back through every intermediary to the original source. The user immediately
sees:

- **Depth** — how many hops from the original
- **Convergence** — "these 12 articles all trace back to one AP wire report"
- **Dead ends** — chains that stop without reaching a primary source
- **Time flow** — when each node published, how the story propagated

No existing tool does this. This is the "I need this" moment for journalists,
analysts, and researchers.

---

## 2. What We Have Today

### Rust Layer (crates/)

| Component | Location | Capability |
|---|---|---|
| `PrimarySourceHunter` | `veracity_core::provenance` | Builds 1-hop evidence chain from article links |
| `EvidenceChainInfo` | `crates/service/src/types.rs` | Chain result: nodes[], has_primary_source, credibility_score |
| `/provenance/trace` | `crates/api/src/routes/api/provenance.rs` | POST endpoint: article_url + links → chain |
| `/provenance/score` | same | POST endpoint: quick numeric score |

### Python Engine (engine/)

| Component | Location | Capability |
|---|---|---|
| `Source` model | `engine/src/models/source.py` | url, title, source_type, credibility_indicators, published_date, is_primary |
| `Claim` model | `engine/src/models/claim.py` | text, status, evidence_chain (list[EvidenceLink]), source_refs |
| `EvidenceLink` | same | source_id, excerpt, supports (bool), confidence |
| `SourceHunter` | `engine/src/agents/source_hunter.py` | Multi-pass search, domain classification, primary source detection |
| `ClaimVerifier` | `engine/src/agents/claim_verifier.py` | Cross-references claims against sources + KG, produces EvidenceChainLink |
| `EvidenceChainLink` | same | source_url, source_title, excerpt, relationship, confidence |

### Gaps

1. **No recursive tracing** — `PrimarySourceHunter.build_chain()` follows article links but does not crawl *those* sources' links recursively
2. **No convergence detection** — no algorithm to detect when multiple chains converge on the same root
3. **No DAG data structure** — chains are flat lists, not a directed acyclic graph
4. **No frontend** — zero UI for provenance visualization
5. **No claim-to-chain bridge** — the Python `ClaimVerifier` produces chains but they're not connected to the Rust provenance system

---

## 3. Data Model

### 3.1 Provenance DAG (New — Python Engine)

```python
class ProvenanceNode(BaseModel):
    """A node in the provenance DAG."""
    id: str                          # deterministic hash of url
    url: str
    title: str
    source_type: str                 # government, academic, news, wire, blog, social, other
    is_primary: bool                 # structural classification, not judgment
    published_date: str | None
    author: str | None
    depth: int                       # hops from the queried claim (0 = the article itself)
    excerpt: str                     # relevant excerpt linking to parent
    credibility_indicators: dict     # structural facts (has_byline, has_date, etc.)

class ProvenanceEdge(BaseModel):
    """A directed edge: child cites parent."""
    source_id: str                   # the citing node
    target_id: str                   # the cited node
    relationship: str                # "cites", "quotes", "references", "republishes"
    excerpt: str                     # the text that establishes the link
    confidence: float                # how certain we are this link exists (0-1)

class ProvenanceDAG(BaseModel):
    """The full provenance graph for a claim."""
    claim_id: str
    claim_text: str
    nodes: list[ProvenanceNode]
    edges: list[ProvenanceEdge]
    root_nodes: list[str]            # node IDs with no outgoing edges (primary sources)
    convergence_points: list[ConvergencePoint]
    dead_ends: list[str]             # node IDs that should have sources but don't
    max_depth: int
    trace_timestamp: str             # when this trace was performed

class ConvergencePoint(BaseModel):
    """Multiple paths converging on the same source."""
    node_id: str                     # the convergence node
    incoming_paths: int              # how many distinct paths lead here
    path_sources: list[str]          # the originating article IDs of each path
    significance: str                # "high" if 5+ paths, "medium" if 3-4, "low" if 2
```

### 3.2 API Contract (New Endpoint)

```
POST /api/investigation/{investigation_id}/provenance/trace
```

**Request:**
```json
{
  "claim_id": "claim-abc123",
  "max_depth": 4,
  "follow_strategy": "breadth_first"
}
```

**Response:**
```json
{
  "dag": {
    "claim_id": "claim-abc123",
    "claim_text": "Global temperatures rose 1.5C since pre-industrial levels",
    "nodes": [
      {
        "id": "node-1",
        "url": "https://example.com/article",
        "title": "Climate Change Update",
        "source_type": "news",
        "is_primary": false,
        "depth": 0,
        "published_date": "2026-03-15"
      },
      {
        "id": "node-2",
        "url": "https://reuters.com/wire/...",
        "title": "Reuters: IPCC confirms...",
        "source_type": "news",
        "is_primary": false,
        "depth": 1
      },
      {
        "id": "node-3",
        "url": "https://ipcc.ch/report/ar6/...",
        "title": "IPCC AR6 Synthesis Report",
        "source_type": "government",
        "is_primary": true,
        "depth": 2
      }
    ],
    "edges": [
      { "source_id": "node-1", "target_id": "node-2", "relationship": "cites" },
      { "source_id": "node-2", "target_id": "node-3", "relationship": "references" }
    ],
    "root_nodes": ["node-3"],
    "convergence_points": [],
    "dead_ends": [],
    "max_depth": 2
  }
}
```

### 3.3 Existing Endpoint Enhancement

The existing `/provenance/trace` stays as-is for the browser extension use case
(quick, 1-hop). The new investigation-scoped endpoint adds recursive depth and
connects to the investigation's claim/evidence graph.

---

## 4. Architecture

### 4.1 Recursive Trace Algorithm

```
trace_claim(claim) → ProvenanceDAG:
  1. Get claim's source_refs → initial URLs
  2. For each URL (breadth-first, up to max_depth):
     a. Scrape page, extract outgoing links
     b. Use LLM to identify which links are citation-links vs navigation
     c. Classify each cited source (SourceHunter._classify_source)
     d. Add node + edge to DAG
     e. If source is NOT primary AND depth < max_depth → enqueue for next level
  3. Detect convergence: nodes with in-degree > 1
  4. Detect dead ends: non-primary nodes at max_depth or with zero outgoing citation-links
  5. Return ProvenanceDAG
```

**Rate limiting:** Max 20 fetches per trace. Beyond that, mark remaining as "unfollowed"
with a reason. User can click "trace deeper" on any node later.

**Caching:** Cache scraped pages by URL+date. A source fetched today doesn't need
re-fetching for another trace within the same investigation.

### 4.2 Component Ownership

| Layer | Component | Responsibility |
|---|---|---|
| **Engine** | `ProvenanceTracer` (new) | Recursive crawl, DAG construction, convergence detection |
| **Engine** | `SourceHunter` (existing) | Source classification, search variations |
| **Engine** | `ContentExtractor` (existing) | Extract citation links from page content |
| **Rust API** | New route handler | Proxy to engine, cache results in Postgres |
| **Rust Service** | Existing provenance service | Keep for browser extension quick-score |
| **Frontend** | `ProvenanceExplorer.svelte` (new) | DAG visualization, interaction |

### 4.3 Storage

Provenance DAGs are stored per-claim in the investigation's Postgres record:

```sql
-- In the investigations-related tables
ALTER TABLE claims ADD COLUMN provenance_dag JSONB;
ALTER TABLE claims ADD COLUMN provenance_traced_at TIMESTAMPTZ;
```

This is denormalized intentionally — the DAG is a cached computation, not a
source of truth. Re-tracing produces a fresh DAG.

---

## 5. Frontend Design

### 5.1 Visual Language

The provenance explorer renders a top-down DAG (claim at top, primary sources at bottom).

```
   [Claim: "Global temps rose 1.5C"]
              │
    ┌─────────┼──────────┐
    ▼         ▼          ▼
 [CNN]    [NYT]     [Guardian]
    │         │          │
    └────┬────┘          │
         ▼               ▼
     [Reuters]      [BBC Wire]
         │               │
         └───────┬───────┘
                 ▼
         [IPCC AR6 Report]  ← PRIMARY SOURCE (green)
```

### 5.2 Node Styling

| Source Type | Color | Icon |
|---|---|---|
| Primary (gov/academic/data) | `#22c55e` (green) | Shield |
| Wire service (AP/Reuters) | `#3b82f6` (blue) | Zap |
| Major news outlet | `#a3a3a3` (neutral) | Newspaper |
| Blog/opinion | `#f59e0b` (amber) | Pen |
| Social media | `#ef4444` (red-ish) | MessageCircle |
| Dead end | `#dc2626` dashed border | AlertTriangle |

Depth is encoded as opacity: depth 0 = full opacity, each hop fades slightly.

### 5.3 Interactions

1. **Click node** → Side panel shows: title, URL, published date, excerpt that links to parent, structural indicators
2. **Click "Trace Deeper"** on any non-primary leaf → triggers recursive trace from that node
3. **Hover edge** → Shows the excerpt/quote that establishes the citation link
4. **Convergence badge** → Orange badge with count on nodes where multiple paths merge. Click shows "5 articles all cite this source"
5. **Dead end badge** → Red dashed border. Tooltip: "This source doesn't cite further — provenance chain ends here"
6. **Time axis toggle** → Switch from structural view to temporal view where x-axis is publication date. Shows propagation speed.
7. **Zoom/pan** → Standard canvas controls for large DAGs

### 5.4 Key Insight Callouts (auto-generated)

The explorer auto-surfaces insights above the graph:

- "15 articles trace back to 1 Reuters wire report" (convergence)
- "3 sources are dead ends — no further citation found" (dead ends)
- "Reached primary source: IPCC AR6 Report (ipcc.ch)" (success)
- "This claim has no traceable primary source" (warning)

### 5.5 Integration Points

- **From Claim Cards** → "Trace provenance" button on each claim in the investigation view
- **From Chat** → When the engine surfaces a claim during inquiry, show a "trace" icon
- **From Monitor** → Articles in the feed have a provenance score badge; click → full explorer

---

## 6. Implementation Sequence

### Phase A: Engine — Recursive Tracer (Python)

1. Create `engine/src/provenance/tracer.py` — `ProvenanceTracer` class
2. Create `engine/src/provenance/models.py` — `ProvenanceNode`, `ProvenanceEdge`, `ProvenanceDAG`, `ConvergencePoint`
3. Extend `ContentExtractor` with `extract_citation_links(html) → list[CitationLink]` — LLM-powered identification of which links are citations vs navigation
4. Wire `SourceHunter._classify_source` for node classification
5. Add convergence detection algorithm (group nodes by URL, count incoming edges)
6. Add dead-end detection (non-primary leaves with no outgoing citation edges)
7. Add FastAPI endpoint: `POST /investigation/{id}/provenance/trace`

### Phase B: Rust API Bridge

1. Add proxy route in `crates/api/src/routes/api/provenance.rs` that calls the engine's new endpoint
2. Add Postgres storage for cached DAGs
3. Extend `EvidenceChainInfo` or create new `ProvenanceDAGResponse` type

### Phase C: Frontend — DAG Visualization

1. Evaluate rendering approach: **d3-dag** (lightweight DAG layout) or **elkjs** (more layout control) or **@xyflow/svelte** (React Flow's Svelte port — interactive nodes out of the box)
2. Create `ProvenanceExplorer.svelte` — main visualization component
3. Create `ProvenanceNode.svelte` — individual node with type-based styling
4. Create `ProvenanceInsights.svelte` — auto-generated callout bar
5. Wire side panel for node detail view
6. Add "Trace provenance" button to claim cards
7. Add temporal view toggle

### Phase D: Polish & Integration

1. Rate limiting and caching in the tracer
2. "Trace deeper" incremental expansion
3. Provenance score badge on Monitor feed items
4. Keyboard shortcuts (arrow keys to navigate graph)
5. Loading states and progressive rendering (show nodes as they're discovered)

---

## 7. What This Does NOT Do

- **No credibility scoring of sources** — we show structure, not judgments
- **No real-time updating** — traces are snapshots. User re-traces for fresh data
- **No cross-investigation linking** — each trace is scoped to one claim. (Future: shared provenance graph across an investigation)
- **No paywalled content** — if a source is behind a paywall, we mark it as "inaccessible" but still show the node

---

## 8. Success Metrics

1. **"Convergence reveal"** — user discovers that N articles trace to 1 source. This is the aha moment.
2. **Trace depth** — average depth of successful traces (target: 3+ hops)
3. **Primary source hit rate** — % of traces that reach at least one primary source
4. **User re-traces** — users clicking "trace deeper" indicates engagement with the feature
5. **Time-to-insight** — how quickly a user can identify the original source of a claim (target: < 30 seconds from click to primary source)

---

## 9. Open Questions

1. **LLM cost per trace** — each hop requires an LLM call to identify citation links. At max_depth=4 with branching, this could be 20+ calls. Need to benchmark cost.
2. **Rendering library** — d3-dag vs elkjs vs @xyflow/svelte. Need a spike to evaluate.
3. **Caching strategy** — per-URL or per-claim? URLs are reusable across claims; claim-level caching is simpler.
4. **Offline/desktop** — the desktop app needs this too. Engine runs locally, but scraping external URLs requires internet. Graceful degradation needed.
