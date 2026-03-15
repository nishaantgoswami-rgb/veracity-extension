# ADR-0015: Three-Mode Architecture — Inquiry, Research, Investigation

**Status:** Proposed — pending implementation planning
**Date:** 2026-03-16
**Deciders:** Nishant

## Context and Problem

Veracity currently runs the same Chief->Assistant->Junior->Synthesizer->Critic pipeline for all investigation depths (Quick/Standard/Deep), just with different tool budgets. Quick takes an hour doing something that should take 10 seconds. The UI is a chat thread with inline progress cards. The investigation visualization (organism) shows nothing useful because it lacks data during early phases.

The fundamental issue: we treat every query as an investigation. Most queries are simple questions that need a fast answer with sources. Only a fraction warrant deep autonomous research.

## Market Position

- Perplexity, ChatGPT, Gemini all do "research" — finding and synthesizing information.
- Nobody does **verification** well — structural reasoning about claims.
- Veracity's differentiator: not speed or source count, but evaluating claims structurally.
- Every mode should show: what was claimed, what evidence exists, and how it connects.
- A 2025 arxiv study ("What do people want to fact-check?") found users submit simple descriptive claims about present-day observables, and 25% of requests are unverifiable (moral judgments, predictions, opinions).

## Decision: Three Distinct Modes

### Inquiry (was "Quick", replaces current chat)

- The default experience. User just asks a question.
- Single chat session with web access — exactly what Perplexity does.
- Can be a long conversation where AI pulls information from the web.
- Most inquiries never escalate. That's fine.
- Can optionally be promoted to Research or Investigation.
- Shown under "Inquiries" in the sidebar.
- **Target:** seconds to respond, like any chat with web search.

### Research (was "Standard")

- User explicitly escalates from an inquiry, or creates directly.
- Creates a workspace with a **FOCUS** (core question/topic).
- Has a **STATIC Knowledge Graph** — only grows through user interaction.
- Multiple inquiries can be associated with one Research workspace.
- User asks questions -> answers enrich the knowledge graph.
- The knowledge graph builds over interaction, is user-driven.
- **Output:** structured claim analysis — claims mapped to evidence, for AND against.
- **Target:** 2-5 minutes per inquiry within the workspace.
- Shown under "Research" in the sidebar.

### Investigation (was "Deep")

- User explicitly escalates from an inquiry, or creates directly.
- Creates a workspace with a **FOCUS**.
- Has an **EVOLVING Knowledge Graph** — grows autonomously.
- Multiple inquiries can be associated with one Investigation workspace.
- The Researcher Engine continuously enriches the graph:
  - Watches for new sources and articles
  - Follows leads and traces citations
  - Re-evaluates claims as new evidence appears
  - Identifies gaps and actively fills them
- User discussions ALSO enrich the graph.
- The organism visualization belongs HERE — it represents the living, evolving nature.
- Full agent hierarchy: Chief->Assistant->Junior->Synthesizer->Critic.
- **Output:** full forensic report with evidence chains, source reliability, narrative landscape.
- **Target:** as long as needed (10-30+ min initial, then continuous).
- Shown under "Investigations" in the sidebar (with live/paused indicator).

## UI Architecture

### Sidebar (clean, minimal, like Claude's sidebar)

```
Veracity
  + New inquiry
  Search
  Settings

  Inquiries
  Research
  Investigations

  Your inquiries will show up here
```

- Three nav sections. No noise.
- Inquiries = chat sessions (ephemeral, scrollable).
- Research = workspaces with static knowledge graphs.
- Investigations = workspaces with living knowledge graphs (green dot = engine active).

### Main Content Area (adapts based on selection)

- Select an inquiry -> chat view (like Perplexity).
- Select a research workspace -> knowledge graph + associated inquiries.
- Select an investigation -> organism + knowledge graph + researcher engine status + associated inquiries.

### Default Screen

Clean input box, ready for a new inquiry. No mode selector. You just ask.

### Escalation Flow

- Inquiry -> "Research this" -> creates Research workspace, associates this inquiry.
- Inquiry -> "Investigate this" -> creates Investigation workspace, Researcher Engine starts immediately.
- Later inquiries can be linked to existing workspaces: "Link to workspace: US-Iran tensions".

## Data Model

```
Inquiry (was "Thread")
  - id, title, messages[], createdAt, updatedAt
  - workspaceId: optional (null = standalone inquiry)
  - Single chat session with web-augmented AI

Workspace
  - id, title/focus, type: "research" | "investigation"
  - knowledgeGraph: claims, evidence, sources, connections
  - workingModel: confidence, stability, gaps
  - inquiryIds: string[] (associated inquiries)
  - createdAt, updatedAt

Workspace::Research
  - Static knowledge graph (user-driven enrichment only)

Workspace::Investigation
  - Evolving knowledge graph (autonomous + user-driven)
  - researcherEngineStatus: "active" | "paused" | "complete"
  - The organism visualization renders this workspace's state
```

## Engine Architecture

### Inquiry

No agent hierarchy. Direct LLM call with web search tool access. Like any AI chat with web browsing.

### Research

Simplified pipeline per inquiry within workspace:

1. Classify the query in context of the workspace focus.
2. Decompose into 2-4 claims.
3. Research each claim in parallel (evidence for AND against).
4. Cross-reference with existing workspace knowledge graph.
5. Produce structured analysis, update knowledge graph.

### Investigation

Full agent hierarchy:

1. Classify + comprehensive planning (5+ LOIs).
2. Multiple gather-analyze cycles.
3. Working model updates with confidence scoring.
4. Autonomous Researcher Engine loop:
   - Knowledge Graph -> Identify Gaps -> Search/Follow leads -> Update Graph
5. Quality critique.
6. Continuous monitoring for new evidence.

## Key Principles

- **Distinct code paths:** Each mode is a fundamentally different code path, NOT the same pipeline with different parameters.
- **Claim as atomic unit:** Every mode extracts, evaluates, and maps claims.
- **Organism earns its place:** The organism visualization is scoped to Investigation mode only, where it represents genuine autonomous evolution.
- **Unverifiable claims handled explicitly:** Veracity decomposes opinions/predictions into checkable sub-claims.
- **Source intelligence compounds:** Source reliability assessments compound over time across all investigations.

## Consequences

- Current "thread" concept becomes "inquiry".
- Current investigation engine is only used for Investigation mode.
- Need new fast path for Inquiry mode (simple LLM + web search).
- Need new Research pipeline (claim decomposition + parallel evidence).
- Need Workspace data model with knowledge graph persistence.
- Need Researcher Engine for autonomous Investigation enrichment.
- Sidebar redesign from thread list to three-section navigation.
- Organism visualization scoped to Investigation workspaces only.
