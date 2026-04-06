# Feature Spec: Question-Driven Research View

> **Priority:** Critical — current research view provides no usable information
> **Status:** Spec Draft
> **Date:** 2026-04-06
> **ADR:** [0023 — Question-Driven Research View](../../docs/0023-question-driven-research-view.md)

---

## 1. Why This Feature Exists

The Research focus view shows a force-directed graph of dots and lines. Users
cannot derive any insight from it. Real-world research is question-driven:
analysts, journalists, and intelligence professionals organize evidence around
specific questions, track sources with provenance, identify gaps, and build
narratives progressively.

Veracity's Research mode is where users curate a static knowledge graph through
multiple inquiry chats. The current graph visualization is an optional lens for
exploring connections — not the primary interface for conducting research.

---

## 2. What Real Research Looks Like

### Intelligence Analysis (OSINT Intelligence Cycle)
Planning → Collection → Processing → Analysis → Dissemination.
Every finding organized around **specific questions** that drive the investigation.

### Investigative Journalism ("Building the Wall")
Documents as bricks, interviews as mortar. A **story board** serves as the roadmap.
Questions formulated at the outset guide the entire process.

### Professional Tools (Palantir Gotham)
Entity graphs + event timelines + geospatial layers. The analyst works WITH the
tool. Every link, merge, annotation recorded with source metadata.

### Common Pattern
1. Questions drive the process
2. Evidence organized per question
3. Sources tracked with provenance
4. Timeline reveals chronological patterns
5. Gaps drive the next action
6. Analyst builds the narrative — tool doesn't presume one

---

## 3. Implementation Layers

### Layer 1: Database — Research Questions

New tables for question-driven organization.

**File:** `config/postgres/init.sql` (add migration)

```sql
-- Research questions that drive a focus
CREATE TABLE IF NOT EXISTS research_questions (
    id TEXT PRIMARY KEY,
    focus_id TEXT NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
    question TEXT NOT NULL,
    position INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'answered', 'parked')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_research_questions_focus ON research_questions(focus_id);

-- Links KG nodes to research questions
CREATE TABLE IF NOT EXISTS question_evidence_links (
    question_id TEXT NOT NULL REFERENCES research_questions(id) ON DELETE CASCADE,
    node_id TEXT NOT NULL REFERENCES kg_nodes(id) ON DELETE CASCADE,
    relevance TEXT NOT NULL DEFAULT 'relevant'
        CHECK (relevance IN ('relevant', 'key', 'tangential')),
    PRIMARY KEY (question_id, node_id)
);
```

### Layer 2: Rust API — CRUD Endpoints

**File:** `crates/api/src/routes/api/investigate.rs` (or new `questions.rs`)

| Method | Path | Purpose |
|--------|------|---------|
| GET | `/focuses/{id}/questions` | List questions for a focus |
| POST | `/focuses/{id}/questions` | Create a research question |
| PUT | `/focuses/{id}/questions/{qid}` | Update question text/status/position |
| DELETE | `/focuses/{id}/questions/{qid}` | Delete a question |
| POST | `/focuses/{id}/questions/{qid}/evidence/{nodeId}` | Link evidence to question |
| DELETE | `/focuses/{id}/questions/{qid}/evidence/{nodeId}` | Unlink evidence |

All scoped by `user_id` via `AuthUser` extractor. Direct Postgres (sqlx), no engine proxy needed.

### Layer 3: Frontend API Client

**File:** `crates/desktop/ui/src/lib/api/questions.ts`

```typescript
export interface ResearchQuestion {
  id: string;
  focus_id: string;
  question: string;
  position: number;
  status: 'open' | 'answered' | 'parked';
  created_at: string;
  evidence_node_ids: string[]; // populated via JOIN
}

export async function fetchQuestions(focusId: string): Promise<ResearchQuestion[]>;
export async function createQuestion(focusId: string, question: string): Promise<ResearchQuestion>;
export async function updateQuestion(focusId: string, questionId: string, data: Partial<ResearchQuestion>): Promise<ResearchQuestion>;
export async function deleteQuestion(focusId: string, questionId: string): Promise<void>;
export async function linkEvidence(focusId: string, questionId: string, nodeId: string): Promise<void>;
export async function unlinkEvidence(focusId: string, questionId: string, nodeId: string): Promise<void>;
```

### Layer 4: Research Desk Component

**File:** `crates/desktop/ui/src/lib/components/focus/ResearchDesk.svelte`

Replaces KnowledgeGraphCanvas as the default view in ResearchWorkspaceView.

#### Layout:
```
.research-desk
├── Questions section
│   ├── "Add question" input
│   └── Question cards (draggable to reorder)
│       ├── Question text (editable)
│       ├── Status badge (open / answered / parked)
│       ├── Evidence items (from linked KG nodes)
│       │   ├── Claim text with source chips
│       │   └── Confidence indicator
│       └── "Link evidence" button (opens node picker)
├── Unlinked Evidence section
│   └── Claims/entities not linked to any question
├── Gaps section
│   └── Questions with 0-1 evidence items highlighted
└── Sources reference
    └── All source nodes, compact list
```

#### Auto-question generation:
When a focus is created from inquiry escalation, generate initial questions from:
- The inquiry queries themselves ("US Iran war latest updates" → "What are the latest developments in the US-Iran war?")
- Gap claims in the KG ("No information on..." → "What are the ceasefire terms?")

### Layer 5: View Switcher Update

**File:** `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`

Change tab order: **Desk** (default) | Graph | Matrix | Timeline

The existing Graph/Matrix/Timeline tabs remain unchanged.

---

## 4. Interaction Design

### Adding a question
User types a question → POST to API → question appears at top → unlinked evidence auto-suggested (keyword match against KG node labels).

### Linking evidence
User clicks "Link evidence" on a question → modal shows unlinked KG nodes → user selects → POST link. OR: drag a node from "Unlinked Evidence" section onto a question.

### Reordering questions
Drag to reorder → PUT with new position values.

### Marking questions
Click status badge to cycle: open → answered → parked.

### From inquiry to question
When an inquiry is linked to a research focus, its query text becomes a suggested question if no matching question exists.

---

## 5. What This Does NOT Do

- Does not auto-answer questions (the user decides)
- Does not assign credibility scores to sources
- Does not remove the graph view (it's an optional tab)
- Does not change the Investigation focus (keeps its briefing view)
- Does not require the engine (research is user-curated)

---

## 6. Success Criteria

- [ ] User can create, edit, reorder, and delete research questions
- [ ] Evidence (KG nodes) can be linked to questions
- [ ] Default view shows questions with evidence, not a raw graph
- [ ] Gaps (questions with thin evidence) are visually highlighted
- [ ] Unlinked evidence is visible and actionable
- [ ] Graph remains accessible via tab
- [ ] Auto-generated questions from escalated inquiries
