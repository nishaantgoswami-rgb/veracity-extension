# ADR-0023: Question-Driven Research View

**Status:** Accepted
**Date:** 2026-04-06
**Supersedes:** None (new capability)
**Related:** ADR-0015 (Three-Mode Architecture), ADR-0022 (Differentiator Features)

---

## Context

The Research focus view currently shows a raw force-directed graph of KG nodes.
This provides no actionable information: users see colored dots connected by lines
with truncated, overlapping labels but cannot derive insights about their research topic.

Real-world research across disciplines (OSINT intelligence analysis, investigative
journalism, professional intelligence tools like Palantir Gotham) follows a consistent
pattern: research is **question-driven**, not graph-driven.

### How research works in the real world

1. **Questions drive the process** — analysts start with specific questions
   ("What happened?", "Who was involved?", "What's the timeline?")
2. **Evidence is organized per question** — not dumped into a graph
3. **Sources are tracked with provenance** — who said what, when, how credible
4. **Timeline** — events are ordered chronologically to reveal patterns
5. **Gaps drive the next action** — what's unknown determines what to investigate next
6. **Synthesis** — the analyst builds a narrative, the tool doesn't presume one

The OSINT intelligence cycle (Planning -> Collection -> Processing -> Analysis ->
Dissemination) structures the workflow as a progression from raw data to actionable
intelligence. Investigative journalism uses the "evidence wall" metaphor: documents
as bricks, connections as mortar, organized around a story board. Palantir Gotham
structures analysis around entity graphs + timelines + geospatial layers, with every
annotation recorded with source metadata.

### The gap

Veracity's Research focus currently:
- Shows a graph that communicates topology but no meaning
- Has no concept of research questions driving the investigation
- Provides no way to organize evidence by question/theme
- Shows no timeline of events
- Does not surface gaps or suggest next steps
- Treats all nodes equally regardless of importance

### Design principles (carried forward)
- **No credibility judgments** — structural facts only, user decides
- **User-curated** — research is the user's workspace, not engine-generated
- **Graph as lens, not default** — the KG remains available as an exploration tool

---

## Decision

Replace the default Research focus view with a **question-driven layout** that
reflects how real-world research is conducted. The force-directed graph moves
to an optional "Graph" tab.

### Default view: Research Desk

The primary view organizes the knowledge base around research questions:

1. **Research Questions** (top)
   - User-defined questions that drive the research
   - Auto-suggested from inquiry queries linked to this focus
   - Each question expands to show relevant evidence

2. **Evidence per Question**
   - Claims and entities linked to each question
   - Each item shows: text, source attribution, confidence level, provenance
   - Items can be dragged between questions

3. **Source Panel**
   - All sources with attribution metadata
   - Grouped by type (news, government, academic, etc.)
   - Shows which claims each source supports

4. **Timeline** (existing tab, promoted)
   - Events and claims ordered chronologically
   - Visual timeline with source markers

5. **Gaps & Next Steps**
   - Questions with thin evidence highlighted
   - Suggested follow-up queries based on gaps

### Data model changes

New table `research_questions`:
```sql
CREATE TABLE research_questions (
    id TEXT PRIMARY KEY,
    focus_id TEXT NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    question TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE question_evidence_links (
    question_id TEXT NOT NULL REFERENCES research_questions(id) ON DELETE CASCADE,
    node_id TEXT NOT NULL REFERENCES kg_nodes(id) ON DELETE CASCADE,
    relevance TEXT DEFAULT 'relevant',
    PRIMARY KEY (question_id, node_id)
);
```

### View hierarchy

```
Research Focus
├── Research Desk (DEFAULT) — question-driven structured view
│   ├── Research Questions section
│   ├── Evidence per question
│   ├── Gaps & suggestions
│   └── Source reference
├── Graph — existing KnowledgeGraphCanvas (optional lens)
├── Matrix — existing (entity relationship matrix)
└── Timeline — existing (chronological event view)
```

---

## Consequences

### Positive
- Research view communicates actual information instead of raw topology
- Matches how analysts, journalists, and researchers actually work
- Questions provide structure that helps users think systematically
- Gaps become visible, driving the next research action
- Evidence organization per question enables focused analysis

### Negative
- Requires new DB tables (research_questions, question_evidence_links)
- Auto-categorization of existing claims to questions is imperfect
- Users accustomed to graph-first tools may initially miss it (mitigated by Graph tab)

### Neutral
- Investigation focus keeps its own briefing view (ADR-0022) — not affected
- The KG data model is unchanged — this is a presentation layer change
- Graph view remains fully functional as an optional tab
