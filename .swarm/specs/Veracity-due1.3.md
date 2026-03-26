# due1.3 — Hypothesis Tracking Panel (ACH-lite)

## Overview

Create an Analysis of Competing Hypotheses (ACH) panel for Investigation Focus. Users can create hypotheses, link evidence nodes as supporting/contradicting, and see a mini ACH matrix.

## Target Files

1. Add types to `crates/desktop/ui/src/lib/types/focus.ts`
2. Create `crates/desktop/ui/src/lib/components/focus/HypothesisPanel.svelte`

## Reference

- Read `crates/desktop/ui/src/lib/components/investigation/ClaimsPanel.svelte` for filter tabs, confidence bars, evidence chain pattern
- Read `crates/desktop/ui/src/lib/components/investigation/NarrativeMap.svelte` for card grid layout with accent colors
- Read `crates/desktop/ui/src/lib/types/focus.ts` for existing `KgNode`, `KgEdge` types

## What To Do

### Types to Add

Append to `crates/desktop/ui/src/lib/types/focus.ts` (do NOT modify existing types):

```typescript
export type HypothesisStatus = 'active' | 'confirmed' | 'refuted' | 'abandoned';
export type EvidenceRelation = 'supports' | 'contradicts' | 'neutral';

export interface HypothesisEvidence {
  node_id: string;
  relation: EvidenceRelation;
  linked_at: string;  // ISO 8601
}

export interface Hypothesis {
  id: string;
  focus_id: string;
  statement: string;
  status: HypothesisStatus;
  confidence: number;  // 0.0 - 1.0, computed from evidence balance
  evidence: HypothesisEvidence[];
  created_at: string;
  updated_at: string;
}
```

## Props Interface

```typescript
interface Props {
  hypotheses: Hypothesis[];
  nodes: KgNode[];
  edges: KgEdge[];
  selectedHypothesisId: string | null;
  onSelectHypothesis: (id: string | null) => void;
  onCreateHypothesis: (statement: string) => void;
  onUpdateHypothesis: (id: string, updates: Partial<Hypothesis>) => void;
}
```

## Component Behavior

### Hypothesis List

1. **Status filter tabs** at the top — same pattern as ClaimsPanel:
   - All | Active | Confirmed | Refuted | Abandoned
   - Count badges per status
   - Color coding: active = `var(--accent-primary)`, confirmed = `var(--accent-success)`, refuted = `var(--accent-danger)`, abandoned = `var(--text-muted)`
2. **Hypothesis cards**: one card per hypothesis
   - Status badge (colored)
   - Statement text
   - Confidence bar (same pattern as ClaimsPanel `.cp-confidence-bar`)
   - Evidence summary: "N supporting, M contradicting, K neutral"
   - Expand toggle to show linked evidence nodes
3. **Expanded evidence section**:
   - List of linked evidence nodes grouped by relation (supports/contradicts/neutral)
   - Each evidence item shows: node label, node_type badge, confidence score
   - Evidence items have colored left border: green (supports), red (contradicts), grey (neutral)
4. **Add hypothesis**: text input + button at the bottom of the list
   - On submit, call `onCreateHypothesis(statement)`
   - Input clears after submit

### Drag-and-Drop Evidence Linking

- Each hypothesis card has a drop zone
- Nodes from the graph canvas can be dragged onto a hypothesis card
- On drop, determine relation automatically:
  - If dropped node has edges to existing supporting nodes → `supports`
  - If dropped node has edges to existing contradicting nodes → `contradicts`
  - Otherwise → `neutral` (user can change)
- Call `onUpdateHypothesis(id, { evidence: [...existing, newLink] })`
- Show a visual drop indicator (dashed border glow) when dragging over a card
- Note: the drag SOURCE is in KnowledgeGraphCanvas — this component only handles the DROP side. Use HTML5 drag-and-drop API (`ondragover`, `ondrop`). The graph canvas must emit `dragstart` with `dataTransfer.setData('application/x-kg-node-id', nodeId)`.

### ACH Mini-Matrix

- Below the hypothesis list, render a compact matrix:
  - Columns = hypotheses (by statement, truncated to 30 chars)
  - Rows = key evidence nodes (top 10 by edge count across all hypotheses)
  - Cells show consistency marks: `+` (supports, green), `-` (contradicts, red), `?` (neutral, grey), empty (not linked)
- This matrix is read-only (no click interactions needed)
- Only show the matrix when there are ≥ 2 hypotheses and ≥ 2 evidence nodes linked

### Selection

- Clicking a hypothesis card calls `onSelectHypothesis(id)` — highlights the card
- Selected card gets `var(--accent-primary)` border
- This selection is separate from node selection (hypothesis selection highlights all linked nodes in the graph via the shared selection store — but that wiring is done in due1.5, not here)

## Component Structure

```svelte
<script lang="ts">
  import type { KgNode, KgEdge, Hypothesis, HypothesisStatus, EvidenceRelation } from '../../types/focus';

  interface Props {
    hypotheses: Hypothesis[];
    nodes: KgNode[];
    edges: KgEdge[];
    selectedHypothesisId: string | null;
    onSelectHypothesis: (id: string | null) => void;
    onCreateHypothesis: (statement: string) => void;
    onUpdateHypothesis: (id: string, updates: Partial<Hypothesis>) => void;
  }

  let {
    hypotheses, nodes, edges,
    selectedHypothesisId, onSelectHypothesis,
    onCreateHypothesis, onUpdateHypothesis
  }: Props = $props();

  // Filter state
  let activeFilter: HypothesisStatus | 'all' = $state('all');

  // Expanded hypothesis tracking
  let expandedIds: Set<string> = $state(new Set());

  // New hypothesis input
  let newStatement: string = $state('');

  // ... derivations for counts, filtered list, ACH matrix data
</script>
```

### Styling

- BEM-like prefixed classes: `.hp-*` (hypothesis panel)
- Follow ClaimsPanel patterns for filter pills, card layout, confidence bars, evidence chain
- ACH matrix: compact table with `font-size: 0.7rem`, fixed cell width 40px
- Drop zone indicator: `outline: 2px dashed var(--accent-primary); outline-offset: -2px`

## What NOT to Do

- Do NOT make this visible for Research Focus — only Investigation Focus uses hypotheses
- Do NOT implement the drag SOURCE here — only the drop TARGET; the graph canvas handles drag start (and that wiring happens separately)
- Do NOT auto-compute hypothesis confidence from evidence — the `confidence` field is provided in the prop data (computed server-side or by the engine)
- Do NOT allow editing hypothesis statement inline — only status changes via `onUpdateHypothesis`
- Do NOT render the ACH matrix for < 2 hypotheses — it's meaningless with one
- Do NOT use a charting library — the ACH matrix is a simple HTML table
- Do NOT add keyboard shortcuts — keep interactions to mouse/touch

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
test -f src/lib/components/focus/HypothesisPanel.svelte && echo "HypothesisPanel OK"
grep "Hypothesis" src/lib/types/focus.ts && echo "Hypothesis types OK"
grep "HypothesisStatus" src/lib/types/focus.ts && echo "HypothesisStatus OK"
grep "EvidenceRelation" src/lib/types/focus.ts && echo "EvidenceRelation OK"
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
