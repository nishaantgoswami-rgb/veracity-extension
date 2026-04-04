# Feature Spec: Theory Board

> **Priority:** #2 of 3 differentiator features
> **Status:** Spec Draft
> **Date:** 2026-04-04
> **Depends on:** Provenance Explorer (Feature #1) — theories reference claims which reference provenance chains
> **Related beads:** Veracity-2m6b (War Room), Veracity-0ww5.6 (Claim cards)

---

## 1. Why This Feature Exists

Every research tool gives you one answer. ChatGPT converges on a single narrative.
Claude produces a synthesized report. Google gives you ranked results.

None of them show you **the argument structure** — that there are multiple plausible
explanations for the same evidence, and the evidence distributes unevenly across them.

The Theory Board is a visual workspace where competing working theories live
side-by-side with equal standing. Evidence flows into theories. The user sees
which theories the evidence supports, which it contradicts, and where the gaps are.

**The user decides what's true. The system shows the shape.**

---

## 2. What We Have Today

### Engine Models

| Component | Location | What It Does |
|---|---|---|
| `WorkingTheory` | `engine/src/models/theory.py` | statement, reasoning_chain, evidence_links[], status, user_id |
| `TheoryEvidenceLink` | same | claim_id, relationship (supports/contradicts/qualifies), strength (0-1) |
| `TheoryStatus` | `engine/src/models/enums.py` | ACTIVE, MERGED, DISMISSED, SUPERSEDED |
| `Synthesizer` agent | `engine/src/agents/synthesizer.py` | Generates theories from evidence snapshots |
| `Critic` agent | `engine/src/agents/critic.py` | Challenges theories, finds weaknesses |
| `EvidenceStore.snapshot()` | `engine/src/models/evidence.py` | Point-in-time view for synthesis |

### Gaps

1. **No frontend** — theories exist in the engine but are invisible to users
2. **No user-created theories** — only the Synthesizer agent creates them
3. **No evidence-balance visualization** — the data exists (support/contradict/strength) but isn't surfaced
4. **No comparison mode** — can't put two theories side-by-side and see differentiating evidence
5. **No theory lifecycle UI** — users can't merge, dismiss, or split theories
6. **No real-time updates** — when new evidence arrives during investigation, theory cards don't update

---

## 3. Data Model Enhancements

### 3.1 Theory Model Extensions (Python Engine)

```python
class WorkingTheory(DataPoint):
    # Existing fields...
    statement: str = ""
    reasoning_chain: str = ""
    evidence_links: list[TheoryEvidenceLink] = Field(default_factory=list)
    status: TheoryStatus = TheoryStatus.ACTIVE
    user_id: str = ""

    # New fields
    created_by: str = "system"           # "system" or "user"
    summary: str = ""                    # one-line plain-language summary
    evidence_balance: EvidenceBalance = Field(default_factory=EvidenceBalance)
    last_updated: str = ""               # ISO timestamp
    parent_theory_id: str | None = None  # if split from another theory
    merged_into_id: str | None = None    # if merged into another theory


class EvidenceBalance(BaseModel):
    """Pre-computed evidence distribution for a theory."""
    supporting_count: int = 0
    contradicting_count: int = 0
    qualifying_count: int = 0
    total_strength: float = 0.0          # sum of supporting strengths
    contra_strength: float = 0.0         # sum of contradicting strengths
    net_support: float = 0.0             # total_strength - contra_strength
    # Normalized 0-1 score: how much evidence favors this theory
    balance_ratio: float = 0.5
```

### 3.2 Theory Comparison (New)

```python
class TheoryComparison(BaseModel):
    """Side-by-side comparison of two theories."""
    theory_a_id: str
    theory_b_id: str
    shared_evidence: list[str]           # claim_ids that appear in both
    unique_to_a: list[str]               # claim_ids only in theory A
    unique_to_b: list[str]               # claim_ids only in theory B
    conflicting: list[ConflictingEvidence]  # same claim, different relationship
    verdict_hint: str                    # "Theory A has stronger primary-source support"
                                         # (structural observation, NOT truth judgment)


class ConflictingEvidence(BaseModel):
    """A claim that has different relationships to two theories."""
    claim_id: str
    claim_text: str
    relationship_to_a: str               # "supports" / "contradicts" / "qualifies"
    relationship_to_b: str
    strength_for_a: float
    strength_for_b: float
```

### 3.3 API Contract

```
GET  /api/investigation/{id}/theories              → list of WorkingTheory with balance
POST /api/investigation/{id}/theories              → create user theory
PUT  /api/investigation/{id}/theories/{theory_id}  → update (edit, dismiss, merge)
GET  /api/investigation/{id}/theories/compare?a={id}&b={id} → TheoryComparison
POST /api/investigation/{id}/theories/{theory_id}/link-evidence → manually link claim
```

---

## 4. Frontend Design

### 4.1 Layout: The Board

The Theory Board is a horizontal layout within the Investigation (War Room) view.

```
┌──────────────────────────────────────────────────────────────────┐
│  THEORIES (3 active)                              [+ New Theory] │
├──────────────────────────────────────────────────────────────────┤
│                                                                  │
│  ┌─────────────┐   ┌─────────────┐   ┌─────────────┐           │
│  │ Theory A     │   │ Theory B     │   │ Theory C     │           │
│  │              │   │              │   │              │           │
│  │ "Supply      │   │ "Regulatory  │   │ "Market      │           │
│  │  chain       │   │  capture     │   │  manipulation│           │
│  │  disruption" │   │  explains    │   │  by major    │           │
│  │              │   │  the price   │   │  players"    │           │
│  │ ████████░░░  │   │ ██████░░░░░  │   │ ███░░░░░░░░  │           │
│  │ 78% support  │   │ 55% support  │   │ 30% support  │           │
│  │              │   │              │   │              │           │
│  │ 12 claims    │   │ 8 claims     │   │ 4 claims     │           │
│  │ 3 contradict │   │ 5 contradict │   │ 6 contradict │           │
│  │              │   │              │   │              │           │
│  │ [Compare]    │   │ [Compare]    │   │ [Compare]    │           │
│  │ [Dismiss]    │   │ [Dismiss]    │   │ [Dismiss]    │           │
│  └─────────────┘   └─────────────┘   └─────────────┘           │
│                                                                  │
│  ─────────────── Evidence Feed ──────────────────               │
│                                                                  │
│  [Claim: "Prices rose 40% in Q1"] ──supports──→ Theory A, B     │
│  [Claim: "No supply shortage reported"] ──contradicts──→ Theory A│
│  [Claim: "SEC investigating 3 firms"] ──supports──→ Theory C     │
│                                                                  │
└──────────────────────────────────────────────────────────────────┘
```

### 4.2 Evidence Balance Bar

Each theory card has a stacked bar:

```
████████████░░░░░░░░  (green = supporting, red = contradicting)
78% net support
```

This is the single most important visual element. At a glance across all theories,
the user sees the evidence landscape.

### 4.3 Comparison Mode

Click [Compare] on any two theories → side-by-side panel:

```
┌──────────────────────────┬──────────────────────────┐
│ Theory A: Supply Chain   │ Theory B: Regulatory     │
├──────────────────────────┼──────────────────────────┤
│ SHARED EVIDENCE (5)      │ SHARED EVIDENCE (5)      │
│ • Price rise 40% Q1     │ • Price rise 40% Q1     │
│ • Demand increased 20%  │ • Demand increased 20%  │
├──────────────────────────┼──────────────────────────┤
│ UNIQUE TO A (7)          │ UNIQUE TO B (3)          │
│ • Container delays      │ • Lobbying spend data   │
│ • Port congestion report │ • Revolving door hires  │
│ • Supplier bankruptcy    │ • Policy timing          │
├──────────────────────────┼──────────────────────────┤
│ CONFLICTING (2)                                     │
│ "No supply shortage" → contradicts A, supports B    │
│ "Industry lobby denied" → supports A, contradicts B │
└─────────────────────────────────────────────────────┘
│                                                     │
│ Structural note: Theory A has more evidence from    │
│ primary sources (3 gov reports). Theory B relies    │
│ more on news reporting (5 articles, 0 primary).     │
└─────────────────────────────────────────────────────┘
```

### 4.4 Interactions

1. **[+ New Theory]** → Modal: enter statement + optional reasoning. System auto-links existing claims.
2. **Drag claim → theory card** → Manually link with relationship picker (supports/contradicts/qualifies)
3. **Click theory card** → Expand: full reasoning chain, all linked claims, provenance depth summary
4. **[Dismiss]** → Theory moves to "dismissed" section (collapsed, recoverable)
5. **[Merge]** → Select target theory. Evidence links merge. Original becomes "merged into X"
6. **[Split]** → Create two child theories from one. Evidence links are cloned, user reassigns.
7. **Evidence feed** → Live feed showing how new evidence maps to theories. Animations show the flow.

### 4.5 Theory Lifecycle States

```
ACTIVE → DISMISSED (user decides it's not worth pursuing)
ACTIVE → MERGED (combined with another theory)
ACTIVE → SUPERSEDED (new evidence fundamentally changes it)
DISMISSED → ACTIVE (user revives a dismissed theory)
```

---

## 5. Architecture

### 5.1 Evidence Balance Computation

When evidence changes (new claim linked, claim removed, strength updated):

1. Recompute `EvidenceBalance` for all active theories in the investigation
2. Emit event via `EventBus`: `theory_balance_updated`
3. Frontend receives via SSE and updates the balance bars

This is a lightweight computation (sum over evidence_links) — no LLM needed.

### 5.2 Auto-Linking New Evidence

When the Synthesizer generates or updates theories:
1. For each new claim, the Synthesizer decides which theories it relates to
2. Creates `TheoryEvidenceLink` with relationship and strength
3. If no theory matches, the claim appears in the "unlinked evidence" section

When a user creates a theory:
1. Run a one-shot LLM call to scan existing claims and suggest links
2. User confirms/rejects suggestions
3. From that point forward, the Synthesizer includes the user theory in its linking

### 5.3 Component Ownership

| Layer | Component | Responsibility |
|---|---|---|
| **Engine** | `TheoryManager` (new) | Balance computation, comparison, merge/split logic |
| **Engine** | `Synthesizer` (existing) | Theory generation, evidence linking |
| **Engine** | `Critic` (existing) | Challenge theories, surface weaknesses |
| **Rust API** | Theory routes (new) | CRUD + comparison endpoint |
| **Frontend** | `TheoryBoard.svelte` (new) | Board layout, drag-drop |
| **Frontend** | `TheoryCard.svelte` (new) | Individual card with balance bar |
| **Frontend** | `TheoryComparison.svelte` (new) | Side-by-side comparison view |
| **Frontend** | `EvidenceFeed.svelte` (new) | Live feed showing evidence → theory flow |

---

## 6. Implementation Sequence

### Phase A: Engine — Theory Manager

1. Add `EvidenceBalance` to `WorkingTheory` model
2. Create `engine/src/theory/manager.py` — balance computation, comparison, merge/split
3. Add comparison algorithm: shared, unique, conflicting evidence
4. Wire auto-linking for user-created theories
5. Add FastAPI endpoints for theory CRUD + comparison

### Phase B: Rust API Bridge

1. Add theory routes in `crates/api/src/routes/api/theories.rs`
2. Proxy to engine endpoints
3. Add SSE endpoint for theory balance updates

### Phase C: Frontend — Theory Board

1. Create `TheoryBoard.svelte` — horizontal card layout
2. Create `TheoryCard.svelte` — balance bar, claim count, actions
3. Create `TheoryComparison.svelte` — side-by-side diff view
4. Create `EvidenceFeed.svelte` — live evidence → theory stream
5. Wire drag-drop for manual evidence linking
6. Add theory creation modal
7. Add dismiss/merge/split interactions

### Phase D: Polish

1. Animation: evidence flowing into theory cards on arrival
2. Keyboard shortcuts for theory navigation
3. "Unlinked evidence" section for orphaned claims
4. Theory history: timeline of how a theory's balance changed over time

---

## 7. What This Does NOT Do

- **No "winner" declaration** — the system never says "Theory A is correct." Balance ratios are descriptive, not prescriptive.
- **No auto-dismiss** — even a theory with 0% support stays active unless the user dismisses it. The user is the analyst.
- **No probability scores** — balance ratios are evidence distribution, NOT Bayesian probabilities. "78% support" means "78% of linked evidence supports this," not "78% chance of being true."
- **No cross-investigation theories** — theories are scoped to one investigation. (Future: theory templates.)

---

## 8. Success Metrics

1. **Theories per investigation** — target: 2+ active theories on average (users are thinking in alternatives)
2. **User-created theories** — % of theories created by users vs. system (target: 30%+)
3. **Comparison usage** — % of investigations where comparison mode is used at least once
4. **Evidence linking** — average claims per theory (target: 5+)
5. **Theory lifecycle actions** — dismiss/merge/split usage indicates engaged analytical thinking
