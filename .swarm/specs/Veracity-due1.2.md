# due1.2 — Timeline View (knowledge evolution)

## Overview

Create a horizontal timeline showing when knowledge was added to the graph — not a timeline of events in the topic, but a meta-timeline of the investigation's own evolution.

## Target File

Create `crates/desktop/ui/src/lib/components/focus/FocusTimelineView.svelte`

## Reference

- Read `crates/desktop/ui/src/lib/components/investigation/TimelineView.svelte` for card-based timeline pattern and CSS variables
- Read `crates/desktop/ui/src/lib/types/focus.ts` for `KgNode`, `KgEdge` types
- Read `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` for prop interface

## What To Do

### Types

Add to `crates/desktop/ui/src/lib/types/focus.ts` (append, do not modify existing types):

```typescript
export type EngineActivityType = 'synthesis' | 'gap_analysis' | 'confidence_update' | 'hypothesis_eval';

export interface EngineActivity {
  id: string;
  focus_id: string;
  activity_type: EngineActivityType;
  description: string;
  created_at: string;  // ISO 8601
  related_node_ids: string[];
}
```

## Props Interface

```typescript
interface Props {
  nodes: KgNode[];
  edges: KgEdge[];
  activities: EngineActivity[];
  selectedNodeId: string | null;
  onSelectNode: (id: string | null) => void;
}
```

## Component Behavior

### Timeline Construction

1. **Horizontal time axis**: left = earliest `created_at` among nodes, right = latest
   - Render tick marks for date boundaries (day or hour depending on range)
   - Use `$derived` to compute the time range and scale factor (pixels per millisecond)
2. **Node dots**: each KgNode is plotted on the timeline at its `created_at` position
   - Vertical position determined by `node_type` grouping:
     - entity → row 0 (top)
     - concept → row 1
     - claim → row 2
     - source → row 3
     - event → row 4
   - Dot color matches `NODE_COLORS` from KnowledgeGraphCanvas (import or re-declare same palette)
   - Dot size: 8px base, +2px per connected edge (same sizing as graph canvas)
   - Dot opacity: `Math.max(0.3, node.confidence_score)`
3. **Engine activity markers** (Investigation Focus only):
   - Rendered as diamond shapes on a separate row below nodes
   - Color: `var(--accent-warning)` for synthesis, `var(--accent-primary)` for others
   - Tooltip on hover showing `activity.description`
   - Connected to related nodes via thin dashed lines
4. **Row labels**: sticky on the left side, showing node_type names

### Interactions

- Clicking a node dot: call `onSelectNode(nodeId)` — shared selection
- Selected node gets accent ring (same `var(--accent-primary)` as graph canvas)
- Horizontal scroll/pan: the timeline container is horizontally scrollable
- Zoom: scroll wheel zooms the time axis (optional stretch goal — if too complex, skip zoom)
- Hover tooltip: shows node label, confidence, created_at, provenance_type

### Styling

- BEM-like prefixed classes: `.ftv-*` (focus timeline view)
- Use CSS variables throughout
- Row height: 40px per node_type row, 32px for activity row
- Left labels column: 100px wide, sticky
- Timeline area: fills remaining width, overflow-x: auto
- Responsive: on mobile (<768px), collapse vertical groups into a single row

## Component Structure

```svelte
<script lang="ts">
  import type { KgNode, KgEdge, EngineActivity, KgNodeType } from '../../types/focus';

  interface Props {
    nodes: KgNode[];
    edges: KgEdge[];
    activities: EngineActivity[];
    selectedNodeId: string | null;
    onSelectNode: (id: string | null) => void;
  }

  let { nodes, edges, activities, selectedNodeId, onSelectNode }: Props = $props();

  const NODE_COLORS: Record<KgNodeType, string> = {
    entity: '#7AB8E6',
    concept: '#E6C97A',
    claim: '#7AE6A0',
    source: '#E67A7A',
    event: '#C97AE6',
  };

  const ROW_ORDER: KgNodeType[] = ['entity', 'concept', 'claim', 'source', 'event'];
  const ROW_HEIGHT = 40;
  const ACTIVITY_ROW_HEIGHT = 32;
  const LABEL_WIDTH = 100;
  const MIN_TIMELINE_WIDTH = 800;

  // Time range
  let timeRange = $derived.by(() => {
    const timestamps = nodes.map(n => new Date(n.created_at).getTime());
    if (timestamps.length === 0) return { min: Date.now(), max: Date.now(), span: 1 };
    const min = Math.min(...timestamps);
    const max = Math.max(...timestamps);
    const span = Math.max(max - min, 1); // prevent division by zero
    return { min, max, span };
  });

  // Position a timestamp on the timeline (0..1 fraction)
  function timePosition(isoDate: string): number {
    const ts = new Date(isoDate).getTime();
    return (ts - timeRange.min) / timeRange.span;
  }

  // Edge count for sizing
  function edgeCount(nodeId: string): number {
    return edges.filter(e => e.from_node_id === nodeId || e.to_node_id === nodeId).length;
  }

  function handleNodeClick(nodeId: string) {
    onSelectNode(nodeId === selectedNodeId ? null : nodeId);
  }
</script>
```

### Template Structure

- Outer `<div class="ftv">` wrapper
- If `nodes.length === 0`: show `<div class="ftv-empty">` with "No timeline data yet" message
- Otherwise:
  - `<div class="ftv-container">` with CSS grid: `grid-template-columns: [LABEL_WIDTH]px 1fr`
    - Left column: row labels (sticky)
    - Right column: `<div class="ftv-scroll">` overflow-x: auto
      - Time axis header with tick marks
      - One row per `ROW_ORDER` entry containing positioned node dots
      - Activity row at bottom (if `activities.length > 0`)
  - Node dots: `<button>` elements with absolute positioning using `left: timePosition(node.created_at) * 100%`
  - Activity markers: diamond-shaped `<button>` elements

## What NOT to Do

- Do NOT confuse this with the existing `TimelineView.svelte` — that renders **topic events**; this renders **KG evolution meta-data**
- Do NOT use D3 for this — pure Svelte HTML/CSS is simpler for a positioned dot chart
- Do NOT put node labels inline on the timeline — use hover tooltips only
- Do NOT make the vertical axis scrollable — only horizontal
- Do NOT import D3 dependencies — this component uses no force simulation
- Do NOT forget to handle the case where all nodes have the same `created_at` (span = 0)
- Do NOT render engine activities when the array is empty — hide the activity row entirely

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
test -f src/lib/components/focus/FocusTimelineView.svelte && echo "FocusTimelineView OK"
grep "EngineActivity" src/lib/types/focus.ts && echo "EngineActivity type OK"
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
