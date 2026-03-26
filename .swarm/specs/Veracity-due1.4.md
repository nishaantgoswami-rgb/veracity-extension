# due1.4 — Gap Detection (ghost nodes)

## Overview

Analyze graph structure for missing knowledge and render "ghost nodes" — dotted outline placeholders that suggest what to investigate next. Clicking a ghost node launches a new inquiry.

## Target Files

1. Create `crates/desktop/ui/src/lib/utils/gapDetection.ts` — pure function, no side effects
2. Update `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` — render ghost nodes

## Reference

- Read `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` (created in 86l9.1) for the D3 rendering pattern
- Read `crates/desktop/ui/src/lib/types/focus.ts` for `KgNode`, `KgEdge`, `KgNodeType` types

## What To Do

### Part 1: Gap Detection Utility

### File: `crates/desktop/ui/src/lib/utils/gapDetection.ts`

```typescript
import type { KgNode, KgEdge, KgNodeType } from '../types/focus';

export interface GhostNode {
  id: string;                    // 'ghost-' prefix + deterministic hash
  suggested_label: string;       // Human-readable suggestion
  suggested_question: string;    // Full question to launch as inquiry
  gap_type: 'unsupported_claim' | 'isolated_source' | 'missing_bridge';
  related_node_ids: string[];    // Existing nodes this ghost connects to
  position_hint: { x: number; y: number } | null;  // Suggested position near related nodes
  priority: number;              // 0-1, higher = more important gap
}

/**
 * Analyze graph structure and detect knowledge gaps.
 * Pure function — no side effects.
 *
 * @param nodes - All KG nodes for this focus
 * @param edges - All KG edges for this focus
 * @param maxGhosts - Maximum ghost nodes to return (default 5)
 * @returns Array of GhostNode suggestions, sorted by priority descending
 */
export function detectGaps(
  nodes: KgNode[],
  edges: KgEdge[],
  maxGhosts: number = 5,
): GhostNode[] {
  const ghosts: GhostNode[] = [];

  // --- Gap Type 1: Unsupported Claims ---
  // Claims with no "supports" evidence edges pointing to them
  const claimNodes = nodes.filter(n => n.node_type === 'claim');
  for (const claim of claimNodes) {
    const supportingEdges = edges.filter(
      e => e.to_node_id === claim.id && e.relationship_type === 'supports'
    );
    if (supportingEdges.length === 0) {
      ghosts.push({
        id: `ghost-unsupported-${claim.id}`,
        suggested_label: `Evidence for: ${truncate(claim.label, 40)}`,
        suggested_question: `Find evidence that supports or refutes the claim: "${claim.label}"`,
        gap_type: 'unsupported_claim',
        related_node_ids: [claim.id],
        position_hint: null,
        priority: 0.9,  // High priority — unsupported claims are critical
      });
    }
  }

  // --- Gap Type 2: Isolated Sources ---
  // Source nodes connected to only one other node (suggest cross-reference)
  const sourceNodes = nodes.filter(n => n.node_type === 'source');
  for (const source of sourceNodes) {
    const connectedEdges = edges.filter(
      e => e.from_node_id === source.id || e.to_node_id === source.id
    );
    const connectedNodeIds = new Set(
      connectedEdges.flatMap(e => [e.from_node_id, e.to_node_id])
        .filter(id => id !== source.id)
    );
    if (connectedNodeIds.size <= 1) {
      const connectedNode = connectedNodeIds.size === 1
        ? nodes.find(n => n.id === [...connectedNodeIds][0])
        : null;
      ghosts.push({
        id: `ghost-isolated-${source.id}`,
        suggested_label: `Cross-reference: ${truncate(source.label, 40)}`,
        suggested_question: connectedNode
          ? `Find additional sources that discuss "${connectedNode.label}" to cross-reference with "${source.label}"`
          : `Find related sources to cross-reference "${source.label}"`,
        gap_type: 'isolated_source',
        related_node_ids: [source.id, ...(connectedNode ? [connectedNode.id] : [])],
        position_hint: null,
        priority: 0.6,
      });
    }
  }

  // --- Gap Type 3: Missing Bridges ---
  // Find disconnected clusters and suggest connecting concepts
  const clusters = findClusters(nodes, edges);
  if (clusters.length > 1) {
    // For each pair of clusters, suggest a bridge
    for (let i = 0; i < clusters.length - 1 && ghosts.length < maxGhosts * 2; i++) {
      for (let j = i + 1; j < clusters.length && ghosts.length < maxGhosts * 2; j++) {
        const clusterA = clusters[i];
        const clusterB = clusters[j];
        // Pick representative nodes (highest edge count in each cluster)
        const repA = pickRepresentative(clusterA, edges, nodes);
        const repB = pickRepresentative(clusterB, edges, nodes);
        if (repA && repB) {
          ghosts.push({
            id: `ghost-bridge-${repA.id}-${repB.id}`,
            suggested_label: `Connection: ${truncate(repA.label, 20)} ↔ ${truncate(repB.label, 20)}`,
            suggested_question: `How are "${repA.label}" and "${repB.label}" related? Find connecting evidence or concepts.`,
            gap_type: 'missing_bridge',
            related_node_ids: [repA.id, repB.id],
            position_hint: null,
            priority: 0.75,
          });
        }
      }
    }
  }

  // Sort by priority descending, take top maxGhosts
  ghosts.sort((a, b) => b.priority - a.priority);
  return ghosts.slice(0, maxGhosts);
}

// --- Helpers (not exported) ---

function truncate(s: string, max: number): string {
  return s.length > max ? s.slice(0, max - 1) + '…' : s;
}

function findClusters(nodes: KgNode[], edges: KgEdge[]): KgNode[][] {
  const parent = new Map<string, string>();
  for (const n of nodes) parent.set(n.id, n.id);

  function find(id: string): string {
    while (parent.get(id) !== id) {
      parent.set(id, parent.get(parent.get(id)!)!);
      id = parent.get(id)!;
    }
    return id;
  }

  function union(a: string, b: string) {
    const ra = find(a);
    const rb = find(b);
    if (ra !== rb) parent.set(ra, rb);
  }

  for (const e of edges) {
    if (parent.has(e.from_node_id) && parent.has(e.to_node_id)) {
      union(e.from_node_id, e.to_node_id);
    }
  }

  const groups = new Map<string, KgNode[]>();
  for (const n of nodes) {
    const root = find(n.id);
    if (!groups.has(root)) groups.set(root, []);
    groups.get(root)!.push(n);
  }

  return [...groups.values()];
}

function pickRepresentative(cluster: KgNode[], edges: KgEdge[], allNodes: KgNode[]): KgNode | null {
  if (cluster.length === 0) return null;
  const clusterIds = new Set(cluster.map(n => n.id));
  let best = cluster[0];
  let bestCount = 0;
  for (const n of cluster) {
    const count = edges.filter(
      e => (e.from_node_id === n.id && clusterIds.has(e.to_node_id)) ||
           (e.to_node_id === n.id && clusterIds.has(e.from_node_id))
    ).length;
    if (count > bestCount) {
      best = n;
      bestCount = count;
    }
  }
  return best;
}
```

Copy the above TypeScript **exactly** into the file.

## Part 2: Render Ghost Nodes in KnowledgeGraphCanvas

### Changes to `KnowledgeGraphCanvas.svelte`

Add these modifications to the existing component created in 86l9.1:

1. **Import**: Add at the top of `<script>`:
   ```typescript
   import { detectGaps, type GhostNode } from '../../utils/gapDetection';
   ```

2. **New prop**: Add to the Props interface:
   ```typescript
   onInvestigateGap?: (question: string) => void;
   ```

3. **Derived ghost nodes**: Add after existing derived values:
   ```typescript
   let ghostNodes = $derived(detectGaps(nodes, edges, 5));
   ```

4. **Render ghost nodes**: In the `buildSimulation()` function, after rendering node circles/labels, add a ghost node rendering section:
   - Create a `<g class="ghost-nodes">` group
   - For each ghost node:
     - Position it near its related nodes (average position of related nodes + small offset)
     - Render a circle with:
       - `fill: none`
       - `stroke: var(--text-muted)`
       - `stroke-dasharray: 4 3`
       - `opacity: 0.5`
       - `r: 12` (slightly larger than normal nodes)
     - Render a `?` text inside the circle
     - On click: call `onInvestigateGap?.(ghostNode.suggested_question)`
   - Ghost nodes do NOT participate in force simulation — they are statically positioned

5. **Tooltip**: On hover of a ghost node, show the `suggested_label` as a title attribute (native tooltip is sufficient for MVP)

### D3 Rendering Addition

Inside `buildSimulation()`, after the label rendering and before the simulation setup, add:

```typescript
    // Ghost nodes (gap suggestions)
    if (ghostNodes.length > 0 && simNodes.length > 0) {
      const ghostGroup = container.append('g').attr('class', 'ghost-nodes');

      for (const ghost of ghostNodes) {
        // Position near related nodes
        const relatedSimNodes = simNodes.filter(sn => ghost.related_node_ids.includes(sn.id));
        let gx = width / 2;
        let gy = height / 2;
        if (relatedSimNodes.length > 0) {
          gx = relatedSimNodes.reduce((s, n) => s + (n.x ?? width / 2), 0) / relatedSimNodes.length + 30;
          gy = relatedSimNodes.reduce((s, n) => s + (n.y ?? height / 2), 0) / relatedSimNodes.length + 30;
        }

        const ghostG = ghostGroup.append('g')
          .attr('transform', `translate(${gx}, ${gy})`)
          .attr('cursor', 'pointer');

        ghostG.append('circle')
          .attr('r', 12)
          .attr('fill', 'none')
          .attr('stroke', 'var(--text-muted)')
          .attr('stroke-dasharray', '4 3')
          .attr('stroke-width', 1.5)
          .attr('opacity', 0.5);

        ghostG.append('text')
          .text('?')
          .attr('text-anchor', 'middle')
          .attr('dy', '0.35em')
          .attr('font-size', '14px')
          .attr('font-weight', '600')
          .attr('fill', 'var(--text-muted)')
          .attr('opacity', 0.6);

        ghostG.append('title')
          .text(ghost.suggested_label);

        ghostG.on('click', (event: MouseEvent) => {
          event.stopPropagation();
          onInvestigateGap?.(ghost.suggested_question);
        });
      }
    }
```

Note: Ghost node positions will be approximate on first render (sim nodes don't have positions yet). Update ghost positions on simulation tick by storing references and updating in the tick handler. If this adds too much complexity, it is acceptable to defer ghost node positioning to after the simulation stabilizes (listen to the `end` event of the simulation).

## What NOT to Do

- Do NOT make ghost nodes participate in force simulation — they are overlay decorations
- Do NOT show more than 5 ghost nodes — it clutters the graph
- Do NOT use text warnings instead of visual ghost nodes — the spec requires dotted-outline circles
- Do NOT make `detectGaps` async — it is a pure synchronous function
- Do NOT add gap detection to the Matrix or Timeline views — only the graph canvas
- Do NOT import external graph analysis libraries — use the union-find algorithm provided above
- Do NOT modify the `GhostNode` type after creation — it is an output-only type

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
test -f src/lib/utils/gapDetection.ts && echo "gapDetection OK"
grep "detectGaps" src/lib/utils/gapDetection.ts && echo "detectGaps function OK"
grep "GhostNode" src/lib/utils/gapDetection.ts && echo "GhostNode type OK"
grep "detectGaps" src/lib/components/focus/KnowledgeGraphCanvas.svelte && echo "Ghost integration OK"
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
