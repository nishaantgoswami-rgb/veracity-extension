# due1.1 — Matrix View (synthesis matrix)

## Overview

Create a synthesis matrix view that shows source inquiries as rows, themes/concepts as columns, and cells indicating which inquiry contributed to which theme. This is the second lens on KG data after the graph canvas.

## Target File

Create `crates/desktop/ui/src/lib/components/focus/MatrixView.svelte`

## Reference

- Read `crates/desktop/ui/src/lib/components/investigation/ClaimsPanel.svelte` for filter bar and card grid patterns
- Read `crates/desktop/ui/src/lib/types/focus.ts` for `KgNode`, `KgEdge` types
- Read `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` for prop interface pattern

## What To Do

### Props Interface

```typescript
interface Props {
  nodes: KgNode[];
  edges: KgEdge[];
  selectedNodeId: string | null;
  onSelectNode: (id: string | null) => void;
  linkedInquiries: { id: string; title: string }[];
}
```

## Component Behavior

### Matrix Construction

1. **Rows** = `linkedInquiries` (one row per source inquiry)
2. **Columns** = Theme clusters derived from `nodes` where `node_type === 'concept'`
   - Group concept nodes into themes by inspecting edges: concept nodes connected to the same claim/entity nodes are the same theme
   - If no concept nodes exist, use unique `relationship_type` values from edges as column headers
3. **Cells** = intersection of inquiry (row) × theme (column)
   - A cell is populated if any node with `provenance_id === inquiry.id` is connected (via edge) to a concept node in that theme column
   - Cell color encodes average confidence: green (>0.7), yellow (0.4–0.7), red (<0.4)
   - Empty cells are rendered with a subtle dashed border and low-opacity background — these represent **gaps**

### Interactions

- Clicking a populated cell: call `onSelectNode(nodeId)` with the highest-confidence node in that cell
- Clicking an empty (gap) cell: no action (gap cells are informational)
- Column headers are sortable: click to sort by column name (alpha) or by fill count (most populated first)
- The matrix container is horizontally scrollable when columns exceed viewport width
- Row headers (inquiry titles) remain sticky on horizontal scroll

### Styling

- Use CSS variables: `var(--bg-secondary)`, `var(--glass-border)`, `var(--text-primary)`, etc.
- Cell dimensions: min 60px × 40px, max 120px × 60px
- Selected node's cell gets `var(--accent-primary)` border ring (3px)
- Use BEM-like prefixed class names: `.mv-*` (matrix view)
- Responsive: on screens < 768px, allow horizontal scroll but keep row headers visible

## Exact Component Structure

```svelte
<script lang="ts">
  import type { KgNode, KgEdge } from '../../types/focus';

  interface Props {
    nodes: KgNode[];
    edges: KgEdge[];
    selectedNodeId: string | null;
    onSelectNode: (id: string | null) => void;
    linkedInquiries: { id: string; title: string }[];
  }

  let { nodes, edges, selectedNodeId, onSelectNode, linkedInquiries }: Props = $props();

  // Sort state
  type SortMode = 'alpha' | 'fill';
  let sortMode: SortMode = $state('alpha');

  // Derive themes (concept nodes)
  let themes = $derived.by(() => {
    const conceptNodes = nodes.filter(n => n.node_type === 'concept');
    if (conceptNodes.length === 0) {
      // Fallback: use unique relationship types as pseudo-themes
      const types = [...new Set(edges.map(e => e.relationship_type))];
      return types.map(t => ({ id: t, label: t, nodeIds: new Set<string>() }));
    }
    return conceptNodes.map(cn => {
      // Find all nodes connected to this concept
      const connected = new Set<string>();
      for (const edge of edges) {
        if (edge.from_node_id === cn.id) connected.add(edge.to_node_id);
        if (edge.to_node_id === cn.id) connected.add(edge.from_node_id);
      }
      return { id: cn.id, label: cn.display_name || cn.label, nodeIds: connected };
    });
  });

  // Sort themes
  let sortedThemes = $derived.by(() => {
    const copy = [...themes];
    if (sortMode === 'alpha') {
      copy.sort((a, b) => a.label.localeCompare(b.label));
    } else {
      // Sort by fill count (most populated first)
      copy.sort((a, b) => {
        const fillA = linkedInquiries.filter(inq =>
          nodes.some(n => n.provenance_id === inq.id && a.nodeIds.has(n.id))
        ).length;
        const fillB = linkedInquiries.filter(inq =>
          nodes.some(n => n.provenance_id === inq.id && b.nodeIds.has(n.id))
        ).length;
        return fillB - fillA;
      });
    }
    return copy;
  });

  // Cell data: get nodes for a given inquiry × theme intersection
  function getCellNodes(inquiryId: string, theme: typeof themes[0]): KgNode[] {
    return nodes.filter(n =>
      n.provenance_id === inquiryId && theme.nodeIds.has(n.id)
    );
  }

  function cellConfidence(cellNodes: KgNode[]): number {
    if (cellNodes.length === 0) return 0;
    return cellNodes.reduce((sum, n) => sum + n.confidence_score, 0) / cellNodes.length;
  }

  function confidenceClass(avg: number): string {
    if (avg > 0.7) return 'high';
    if (avg > 0.4) return 'medium';
    return 'low';
  }

  function handleCellClick(cellNodes: KgNode[]) {
    if (cellNodes.length === 0) return;
    // Select the highest-confidence node in the cell
    const best = cellNodes.reduce((a, b) => a.confidence_score >= b.confidence_score ? a : b);
    onSelectNode(best.id === selectedNodeId ? null : best.id);
  }

  function toggleSort() {
    sortMode = sortMode === 'alpha' ? 'fill' : 'alpha';
  }
</script>
```

### Template

- Outer `<div class="mv">` wrapper
- Sort toggle button at top right
- `<div class="mv-scroll">` — overflow-x: auto container
  - `<table class="mv-table">`
    - `<thead>`: first cell empty (corner), then theme column headers
    - `<tbody>`: one `<tr>` per inquiry, with sticky `<th>` for inquiry title, then `<td>` per theme
  - Each `<td>` shows confidence percentage if populated, or dashed outline if empty
- If no themes and no inquiries: show `<div class="mv-empty">` with "No matrix data yet" message

### Styling Pattern

Follow the ClaimsPanel pattern:
- `.mv` root, `.mv-scroll`, `.mv-table`, `.mv-header-cell`, `.mv-row-header`, `.mv-cell`, `.mv-cell.high`, `.mv-cell.medium`, `.mv-cell.low`, `.mv-cell.gap`, `.mv-cell.selected`, `.mv-sort-btn`, `.mv-empty`

## What NOT to Do

- Do NOT render a full chart library (no Chart.js, Recharts, etc.) — this is a simple HTML table with CSS
- Do NOT make cells non-clickable — populated cells must call `onSelectNode`
- Do NOT use fixed table width — it must scroll horizontally when columns exceed viewport
- Do NOT duplicate the theme derivation logic — keep it in one `$derived` block
- Do NOT use `$effect` for sorting — use `$derived` (pure derivation, no side effects)
- Do NOT add drag-and-drop to the matrix — that is for HypothesisPanel only
- Do NOT show more than ~20 columns — if there are more concept nodes, group/collapse them

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
test -f src/lib/components/focus/MatrixView.svelte && echo "MatrixView OK"
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
