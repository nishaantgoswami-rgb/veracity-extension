# ADR-0022: Three Differentiator Features — Provenance Explorer, Theory Board, Living Investigation

- **Status:** Accepted
- **Date:** 2026-04-04
- **Deciders:** Core team
- **Technical Story:** Define the three features that differentiate Veracity from ChatGPT/Claude research and establish implementation priority
- **Supersedes:** None
- **Superseded by:** None

## Context

ChatGPT's Deep Research and Claude's research capabilities have raised the bar for AI-assisted research. Both offer:

- Deep single-question research with web search
- Source citation with links
- Fast, polished reports

Veracity's Inquiry tier competes directly with these and will initially feel weaker (less search infrastructure, smaller model fleet). Competing on the same axis — "ask a question, get an answer" — is not a viable strategy.

However, both ChatGPT and Claude share fundamental limitations that no amount of engineering will fix because they are architectural:

1. **Ephemeral research** — results are text in a conversation. No persistent structure. No accumulation across sessions.
2. **Single narrative** — they converge on one answer. Real investigation requires holding multiple competing explanations simultaneously.
3. **Flat citations** — they link to sources but never trace the chain: who cited whom, how deep does it go, where do multiple paths converge.
4. **AI decides truth** — they make credibility judgments for the user. The user receives a verdict, not a view of the evidence structure.
5. **One-shot** — research ends when the response is complete. The system never returns with new information.

These are not bugs in their products — they are consequences of the conversational AI paradigm. Veracity's architecture (persistent knowledge graph, multi-agent investigation engine, evidence store with provenance) is designed to exploit exactly these gaps.

### Competitive Analysis

| Capability | ChatGPT Deep Research | Claude Research | Perplexity | Veracity |
|---|---|---|---|---|
| Quick answer quality | Excellent | Excellent | Excellent | Good (table stakes) |
| Source citation | Yes (flat) | Yes (flat) | Yes (flat) | Yes + recursive chain |
| Persistent knowledge | No | No | Collections (flat) | Knowledge graph |
| Multiple theories | No | No | No | First-class concept |
| Provenance tracing | No | No | No | Recursive DAG |
| Background enrichment | No | No | No | Scheduled cycles |
| Evidence structure viz | No | No | No | Theory Board + Provenance Explorer |

## Decision

We will build three differentiator features in sequence. Each builds on the previous:

### Feature 1: Provenance Explorer (Priority: First)

**What:** Click any claim, see a directed acyclic graph tracing it back through every intermediary to the original source.

**Why first:**
- Most visually immediate — produces "I've never seen this before" reaction
- Least new infrastructure — we have `PrimarySourceHunter`, `SourceHunter`, `ClaimVerifier`, and provenance API endpoints already
- Most defensible — recursive provenance tracing with convergence detection is genuinely hard to replicate
- Delivers value independently — useful even without Theory Board or Living Investigation

**Key capabilities:**
- Recursive source tracing (up to 4 hops, rate-limited to 20 fetches)
- Convergence detection ("15 articles trace to 1 Reuters wire report")
- Dead end detection (chains that stop without reaching a primary source)
- Source classification by type (government, academic, news, wire, blog, social)
- Time dimension (publication dates showing propagation speed)

**New components:** `ProvenanceTracer` (engine), `ProvenanceExplorer.svelte` (frontend), DAG data model

**Full spec:** `specs/product-roadmap/feature-01-provenance-explorer.md`

### Feature 2: Theory Board (Priority: Second)

**What:** Side-by-side theory cards where evidence flows visually into competing explanations, with evidence balance bars showing support/contradict ratios.

**Why second:**
- Deepest philosophical differentiator — no other tool maintains multiple working theories
- Requires Provenance Explorer — theories reference claims which reference provenance chains
- More UI complexity — drag-drop, comparison mode, merge/split lifecycle
- Requires user education — the concept of "multiple theories with equal standing" is unfamiliar to most users

**Key capabilities:**
- Evidence balance visualization (stacked bar per theory)
- Side-by-side comparison (shared evidence, unique evidence, conflicting evidence)
- User-created theories (not just AI-generated)
- Theory lifecycle (active, dismissed, merged, superseded)
- Auto-linking of new evidence to existing theories

**New components:** `TheoryManager` (engine), `TheoryBoard.svelte` (frontend), comparison algorithm

**Full spec:** `specs/product-roadmap/feature-02-theory-board.md`

### Feature 3: Living Investigation (Priority: Third)

**What:** Investigations that keep working after you close the tab. Background enrichment discovers new evidence, shifts theory balances, and generates a briefing when you return.

**Why third:**
- Stickiest feature (brings users back daily) but requires the most infrastructure
- Depends on both Provenance Explorer and Theory Board — enrichment adds evidence that flows into provenance DAGs and theory balances
- Requires background job scheduling, state diffing, and notification system
- The "demo that sells" — but only works if the underlying visualization (Features 1+2) is already compelling

**Key capabilities:**
- Scheduled background enrichment cycles (configurable interval)
- Change detection and activity feed
- "Welcome back" briefing with theory shift summaries
- Timeline scrubber showing investigation evolution
- Enrichment controls (focus queries, watch sources, pause/resume)

**New components:** `EnrichmentScheduler`, `EnrichmentRunner`, `DiffComputer`, `BriefingGenerator` (engine), `TimelineScrubber.svelte`, `ActivityFeed.svelte`, `InvestigationBriefing.svelte` (frontend)

**Full spec:** `specs/product-roadmap/feature-03-living-investigation.md`

### Sequencing Rationale

```
Feature 1: Provenance Explorer
   └──→ Feature 2: Theory Board (references provenance chains)
            └──→ Feature 3: Living Investigation (enriches both)
```

Each feature is independently valuable but the combination is multiplicative:
- Provenance Explorer alone: "trace any claim to its source"
- \+ Theory Board: "see how traced evidence distributes across competing explanations"
- \+ Living Investigation: "come back tomorrow and the evidence has grown, theories have shifted"

## Consequences

### Positive

- **Clear product differentiation** — none of these features exist in ChatGPT, Claude, or Perplexity
- **Defensible moat** — the combination of recursive provenance + multi-theory management + background enrichment is architecturally complex to replicate
- **Leverages existing infrastructure** — engine agents, evidence store, Cognee KG, provenance service are already built
- **Aligned with product philosophy** — structural reasoning, no credibility judgments, user-as-analyst
- **Sequential delivery** — each feature ships independently and adds value

### Negative

- **LLM cost** — provenance tracing and enrichment cycles make multiple LLM calls per operation. Need cost monitoring and rate limiting.
- **Complexity** — three major features across engine, API, and frontend. Risk of scope creep.
- **Onboarding** — these concepts (provenance DAG, competing theories, living investigation) are unfamiliar to most users. UI must be self-explanatory.
- **Background jobs** — Living Investigation requires reliable job scheduling. APScheduler in Python is simpler than Celery but less robust. May need to upgrade later.

### Deferred Decisions

- **Rendering library for DAG visualization** — d3-dag vs elkjs vs @xyflow/svelte. Needs a spike.
- **Background job framework** — APScheduler (simple) vs Celery (robust) vs custom. Start with APScheduler, upgrade if needed.
- **Cross-investigation features** — shared provenance graphs, theory templates, investigation linking. Deferred to Phase 3+.
- **Notification channels** — in-app only for now. Email/webhook in future.

### Relationship to Existing ADRs

- **ADR-0014 (Cognee):** These features run on the Cognee-backed investigation engine. The agent hierarchy (SourceHunter, ClaimVerifier, Synthesizer, Critic) powers all three features.
- **ADR-0015 (Three Modes):** Provenance Explorer lives in all three modes (quick trace in Inquiry, full DAG in Research/Investigation). Theory Board and Living Investigation are Investigation-mode only.
- **ADR-0019 (Workspace Behavioral Types):** Investigation workspaces gain background enrichment as a workspace behavior. This extends the behavioral type model.
- **ADR-0020 (Evidence Contract):** Provenance DAGs and theory balances become part of the evidence contract for Investigation workspaces.
