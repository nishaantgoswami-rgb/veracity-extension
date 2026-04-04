# Feature Spec: Living Investigation

> **Priority:** #3 of 3 differentiator features
> **Status:** Spec Draft
> **Date:** 2026-04-04
> **Depends on:** Provenance Explorer (#1) + Theory Board (#2) — the living investigation enriches both
> **Related beads:** Veracity-kz7g.4 (Monitor relevance + workspace re-entry), Veracity-0ww5.2 (Narrative Mapping)

---

## 1. Why This Feature Exists

ChatGPT gives you a report and it's done. Claude researches and delivers. Both are
**one-shot** — you get an answer, the system stops thinking.

A real investigation doesn't work that way. New information surfaces daily. Sources
publish follow-ups. Government reports drop. Court filings appear. The story evolves.

The Living Investigation is an investigation workspace that **keeps working after
you close the tab**. When you come back, the graph has grown. New evidence has
arrived. Theories have shifted. You get a briefing on what changed.

This is the feature that makes Veracity sticky — you come back because your
investigation is alive.

---

## 2. What We Have Today

### Engine (Investigation Orchestrator)

| Component | Location | What It Does |
|---|---|---|
| `InvestigationOrchestrator` | `engine/src/orchestrator/investigation.py` | Coordinates multi-agent investigation flow |
| `SourceHunter` | `engine/src/agents/source_hunter.py` | Multi-pass web search with query variations |
| `ContentExtractor` | `engine/src/agents/content_extractor.py` | Extract claims from scraped content |
| `ClaimVerifier` | `engine/src/agents/claim_verifier.py` | Cross-reference claims against sources + KG |
| `NarrativeAnalyst` | `engine/src/agents/narrative_analyst.py` | Detect framing and perspective differences |
| `TimelineBuilder` | `engine/src/agents/timeline_builder.py` | Build event timelines from evidence |
| `Synthesizer` | `engine/src/agents/synthesizer.py` | Generate theories from evidence snapshots |
| `Critic` | `engine/src/agents/critic.py` | Challenge theories, find weaknesses |
| `EventBus` | `engine/src/orchestrator/event_bus.py` | Internal pub/sub for agent coordination |
| `EvidenceStore` | `engine/src/models/evidence.py` | Thread-safe, snapshotable evidence store |

### What Works

- The agent hierarchy exists and can run investigation flows
- The event bus enables agent-to-agent communication
- The evidence store supports concurrent writes (multiple juniors)
- The synthesizer can snapshot evidence and produce theories

### Gaps

1. **No background execution** — investigations run synchronously during a request, not as background jobs
2. **No scheduling** — no mechanism to re-run source hunting on a schedule (e.g., daily)
3. **No change detection** — no way to know what's new since last user visit
4. **No activity feed / briefing** — no way to summarize "what happened while you were away"
5. **No timeline scrubber** — no way to see the investigation's evolution over time
6. **No notification system** — no way to alert users that something significant changed
7. **No incremental enrichment** — each investigation run starts fresh rather than building on previous runs

---

## 3. Data Model

### 3.1 Investigation Lifecycle (Enhanced)

```python
class InvestigationState(str, Enum):
    """State machine for investigation lifecycle."""
    CREATED = "created"          # Investigation exists, no work done
    RUNNING = "running"          # Active investigation cycle in progress
    IDLE = "idle"                # Between cycles, waiting for next scheduled run
    PAUSED = "paused"            # User paused background enrichment
    COMPLETED = "completed"      # User marked as done
    ARCHIVED = "archived"        # Archived but queryable


class EnrichmentCycle(BaseModel):
    """Record of one enrichment cycle (a complete pass of the agent pipeline)."""
    id: str
    investigation_id: str
    started_at: str                           # ISO timestamp
    completed_at: str | None
    trigger: str                              # "user_initiated", "scheduled", "monitor_alert"
    agents_run: list[str]                     # which agents participated
    evidence_added: int                       # count of new evidence items
    claims_added: int                         # count of new claims
    claims_updated: int                       # claims whose status changed
    theories_affected: list[str]              # theory IDs whose balance shifted
    sources_discovered: int                   # new sources found
    summary: str                              # LLM-generated one-paragraph summary


class InvestigationTimeline(BaseModel):
    """Full timeline of an investigation's evolution."""
    investigation_id: str
    cycles: list[EnrichmentCycle]
    total_evidence: int
    total_claims: int
    total_theories: int
    total_sources: int
    first_cycle: str                          # timestamp
    last_cycle: str                           # timestamp
```

### 3.2 Activity Feed / Briefing

```python
class ActivityEvent(BaseModel):
    """A single event in the investigation activity feed."""
    id: str
    investigation_id: str
    timestamp: str
    event_type: str                           # see below
    headline: str                             # human-readable one-liner
    detail: str                               # expanded explanation
    related_ids: dict                         # {"claim_id": "...", "theory_id": "..."}
    significance: str                         # "high", "medium", "low"


# Event types:
# - "evidence_added"         — new evidence item discovered
# - "claim_extracted"        — new claim extracted from source
# - "claim_status_changed"   — claim went from unverified → verified/disputed
# - "theory_balance_shifted" — a theory's support ratio changed significantly
# - "convergence_detected"   — multiple sources traced to same origin
# - "contradiction_found"    — new evidence contradicts existing claim
# - "new_narrative_frame"    — narrative analyst detected new framing
# - "dead_end_found"         — provenance trace hit a dead end
# - "primary_source_found"   — trace reached a primary source
# - "source_published"       — a tracked source published new content


class Briefing(BaseModel):
    """Summary of changes since user's last visit."""
    investigation_id: str
    since: str                                # last visit timestamp
    high_significance_events: list[ActivityEvent]
    theory_shifts: list[TheoryShiftSummary]
    new_evidence_count: int
    new_claims_count: int
    new_sources_count: int
    narrative_summary: str                    # LLM-generated "here's what changed"


class TheoryShiftSummary(BaseModel):
    """How a theory's standing changed since last visit."""
    theory_id: str
    theory_statement: str
    previous_balance: float                   # balance_ratio at last visit
    current_balance: float
    delta: float                              # positive = gained support
    key_evidence: list[str]                   # claim IDs that caused the shift
    shift_explanation: str                    # one-liner: "New government report strengthened this theory"
```

### 3.3 Scheduling

```python
class EnrichmentSchedule(BaseModel):
    """Background enrichment schedule for an investigation."""
    investigation_id: str
    enabled: bool = True
    interval_hours: int = 24                  # how often to run
    next_run: str                             # ISO timestamp
    max_cycles: int | None = None             # stop after N cycles (None = unlimited)
    focus_queries: list[str]                  # what to search for in each cycle
    watch_sources: list[str]                  # URLs to re-check for updates
    last_run: str | None
```

### 3.4 API Contract

```
# Background enrichment
POST /api/investigation/{id}/enrichment/start     → start background enrichment
POST /api/investigation/{id}/enrichment/pause      → pause
POST /api/investigation/{id}/enrichment/resume     → resume
GET  /api/investigation/{id}/enrichment/status     → current state + schedule

# Activity feed
GET  /api/investigation/{id}/activity              → paginated activity events
GET  /api/investigation/{id}/activity/since?ts=... → events since timestamp

# Briefing
GET  /api/investigation/{id}/briefing              → changes since last visit

# Timeline
GET  /api/investigation/{id}/timeline              → full investigation timeline
GET  /api/investigation/{id}/timeline/snapshot?cycle={id} → state at a specific cycle
```

---

## 4. Architecture

### 4.1 Background Enrichment Loop

```
┌─────────────────────────────────────────────────┐
│              Enrichment Scheduler                │
│  (Celery/APScheduler/simple cron in engine)     │
└──────────────────────┬──────────────────────────┘
                       │ triggers
                       ▼
┌─────────────────────────────────────────────────┐
│           Enrichment Cycle Runner                │
│                                                  │
│  1. Load investigation state + evidence store    │
│  2. Run SourceHunter with focus_queries          │
│  3. Check watch_sources for updates              │
│  4. For new content → ContentExtractor           │
│  5. For new claims → ClaimVerifier               │
│  6. If new evidence → NarrativeAnalyst           │
│  7. Snapshot → Synthesizer (update theories)     │
│  8. Critic reviews any shifted theories          │
│  9. Compute diffs → generate ActivityEvents      │
│  10. Save EnrichmentCycle record                 │
│  11. Emit notifications if high-significance     │
└─────────────────────────────────────────────────┘
```

### 4.2 Change Detection

After each enrichment cycle, compute diffs against the previous cycle:

- **New evidence**: items in current store not in previous snapshot
- **Changed claims**: claims whose status or confidence changed
- **Theory shifts**: theories whose balance_ratio changed by > 0.1
- **New convergence**: provenance nodes that gained new incoming paths
- **New narrative frames**: frames detected by NarrativeAnalyst not in prior set

Each diff generates `ActivityEvent` objects with significance scoring:

| Event | Significance |
|---|---|
| Primary source found | High |
| Theory balance shifted > 20% | High |
| Contradiction found in verified claim | High |
| New evidence added | Medium |
| Claim status changed | Medium |
| New narrative frame detected | Medium |
| Source updated with minor changes | Low |
| Theory balance shifted < 10% | Low |

### 4.3 Briefing Generation

When user opens an investigation:

1. Fetch `ActivityEvent` records since `user.last_visit_at`
2. Filter to high + medium significance
3. Compute theory shift summaries
4. Run one LLM call to generate `narrative_summary` from the events
5. Return `Briefing` object

The briefing is **not** a full re-analysis — it's a summary of recorded diffs.
Cheap to compute, rich in insight.

### 4.4 Timeline Scrubber

The timeline is built from `EnrichmentCycle` records:

```
Cycle 1       Cycle 2       Cycle 3       Cycle 4      Now
──●────────────●────────────●────────────●─────────────●──
  │            │            │            │
  3 sources    +5 sources   +2 sources   +8 sources
  2 claims     +4 claims    +1 claim     +6 claims
  1 theory     1 theory     2 theories   2 theories
               └ new evidence weakened Theory A
                             └ user created Theory B
                                          └ Theory B gained primary source support
```

Each point on the timeline is a snapshot. The user can click any point to see the
investigation's state at that moment — evidence counts, theory balances, claim
statuses. Diff-highlight shows what changed between any two points.

### 4.5 Notification Channels

Phase 1: In-app only (badge on investigation in workspace list, briefing on open)

Phase 2 (future): Email digest — daily summary of all active investigations with
high-significance events. Optional webhook for integration with Slack/Discord.

### 4.6 Component Ownership

| Layer | Component | Responsibility |
|---|---|---|
| **Engine** | `EnrichmentScheduler` (new) | Schedule and trigger enrichment cycles |
| **Engine** | `EnrichmentRunner` (new) | Execute one enrichment cycle end-to-end |
| **Engine** | `DiffComputer` (new) | Compare pre/post cycle state, generate ActivityEvents |
| **Engine** | `BriefingGenerator` (new) | Compute briefing from activity events |
| **Engine** | All existing agents | Do their jobs within enrichment cycles |
| **Rust API** | Enrichment routes (new) | Start/pause/resume, status |
| **Rust API** | Activity routes (new) | Feed, briefing, timeline |
| **Frontend** | `InvestigationBriefing.svelte` (new) | "Welcome back" briefing panel |
| **Frontend** | `ActivityFeed.svelte` (new) | Scrollable event log |
| **Frontend** | `TimelineScrubber.svelte` (new) | Visual timeline with snapshots |
| **Frontend** | Investigation list badge (modify) | Show activity count since last visit |

---

## 5. Frontend Design

### 5.1 Briefing Panel (on investigation open)

When a user opens an investigation that has had enrichment cycles since their last visit:

```
┌──────────────────────────────────────────────────────┐
│  Welcome back. Here's what happened since Mar 30.    │
│                                                       │
│  ● 8 new sources discovered                          │
│  ● 6 new claims extracted                            │
│  ● Theory A weakened: 78% → 58% support              │
│    └ New government report contradicts supply         │
│      chain disruption narrative                       │
│  ● Theory B strengthened: 55% → 72% support          │
│    └ SEC filing corroborates regulatory capture       │
│  ● Convergence detected: 4 articles trace back       │
│    to single industry press release                   │
│                                                       │
│  "Since your last visit, new evidence from a DoE     │
│   report and SEC filings has significantly shifted    │
│   the evidence balance toward regulatory capture      │
│   (Theory B). A convergence analysis revealed that    │
│   several pro-industry articles share a common        │
│   source — an industry association press release."    │
│                                                       │
│  [Dismiss]                          [Show Details]    │
└──────────────────────────────────────────────────────┘
```

### 5.2 Activity Feed

Right panel or tab in the investigation view:

```
┌─────────────── Activity ─────────────────┐
│                                           │
│  Apr 3, 2026 — Cycle #4                  │
│  ▲ HIGH  Theory A balance shifted -20%   │
│  ▲ HIGH  Primary source found: DoE.gov   │
│  ● MED   3 new claims extracted          │
│  ● MED   New narrative frame: "energy    │
│           industry perspective"           │
│  ○ LOW   2 sources updated (minor)       │
│                                           │
│  Apr 1, 2026 — Cycle #3                  │
│  ● MED   User created Theory B           │
│  ● MED   1 new claim extracted           │
│  ○ LOW   Theory B balance: 55%           │
│                                           │
│  Mar 30, 2026 — Cycle #2                  │
│  ...                                      │
└───────────────────────────────────────────┘
```

### 5.3 Timeline Scrubber

Bottom bar in the investigation view (collapsible):

```
Cycle 1          Cycle 2          Cycle 3          Cycle 4          Now
──●───────────────●───────────────●───────────────●───────────────●──
  3 src, 2 clm    8 src, 6 clm    9 src, 7 clm    17 src, 13 clm
  1 theory         1 theory         2 theories       2 theories
                                    [user action]

  ◄ Drag to see investigation state at any point ►
```

Click a point → the investigation view shows the state at that snapshot.
Evidence, claims, theories, and provenance DAGs are all rendered as of that moment.
A "diff mode" toggle highlights what changed between the selected point and now.

### 5.4 Enrichment Controls

Settings panel within the investigation:

```
┌─────────── Background Enrichment ───────────┐
│                                               │
│  Status: ● Active (next run: Apr 5 08:00)    │
│                                               │
│  Interval: [Every 24 hours ▾]                │
│                                               │
│  Focus queries:                               │
│  • "energy price manipulation 2026"           │
│  • "SEC investigation commodity markets"      │
│  • [+ Add query]                              │
│                                               │
│  Watch sources:                               │
│  • sec.gov/litigation/releases               │
│  • energy.gov/reports                         │
│  • [+ Add URL]                                │
│                                               │
│  [Pause Enrichment]    [Run Now]              │
└───────────────────────────────────────────────┘
```

---

## 6. Implementation Sequence

### Phase A: Engine — Background Enrichment

1. Create `engine/src/enrichment/scheduler.py` — APScheduler-based background job scheduling
2. Create `engine/src/enrichment/runner.py` — single enrichment cycle execution
3. Create `engine/src/enrichment/diff.py` — pre/post cycle state comparison
4. Add `EnrichmentCycle` storage in Postgres (via SQLAlchemy or raw SQL)
5. Add `ActivityEvent` storage and query
6. Wire existing agents into the enrichment runner
7. Add FastAPI endpoints for enrichment control

### Phase B: Briefing + Activity Feed

1. Create `engine/src/enrichment/briefing.py` — briefing computation from activity events
2. Add "last visited" tracking per user per investigation
3. Add FastAPI endpoints for briefing + activity feed
4. Add significance scoring to activity events

### Phase C: Rust API Bridge

1. Add enrichment control routes
2. Add activity feed + briefing routes
3. Add SSE endpoint for real-time activity events (live feed)
4. Track `last_visited_at` in user session

### Phase D: Frontend

1. Create `InvestigationBriefing.svelte` — welcome-back panel
2. Create `ActivityFeed.svelte` — scrollable event log with significance icons
3. Create `TimelineScrubber.svelte` — visual timeline with click-to-snapshot
4. Create `EnrichmentSettings.svelte` — background enrichment controls
5. Add investigation list badge (unread activity count)
6. Wire SSE for live activity updates

### Phase E: Polish

1. Progressive loading (show investigation immediately, briefing loads async)
2. Diff-highlight mode in timeline scrubber
3. "Run Now" instant enrichment trigger
4. Investigation "pulse" animation (subtle glow on workspace card when new activity)
5. Desktop notification integration

---

## 7. What This Does NOT Do

- **No autonomous decision-making** — the system enriches evidence but never dismisses theories, marks claims as true/false, or takes actions on behalf of the user
- **No unlimited background work** — enrichment cycles are bounded (max 20 fetches per cycle, configurable)
- **No cross-investigation enrichment** — each investigation is independent. (Future: shared watch sources)
- **No real-time web monitoring** — this is periodic polling, not live stream. Intervals are hours, not seconds.

---

## 8. Success Metrics

1. **Return rate** — % of users who return to an investigation after 24+ hours (target: 60%+)
2. **Briefing engagement** — % of briefings where user clicks "Show Details" (target: 40%+)
3. **Enrichment cycles per investigation** — average number of background cycles (target: 5+)
4. **Time-in-investigation** — session length increases with enrichment activity
5. **Investigation lifespan** — days between creation and completion/archive (target: 7+ days for active investigations)
6. **The demo metric** — "come back tomorrow and see what's new" results in actual new content 90%+ of the time
