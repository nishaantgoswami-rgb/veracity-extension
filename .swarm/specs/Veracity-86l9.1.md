# 86l9.1 — Install D3-force + create KnowledgeGraphCanvas component

## Overview

## Target File

`crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte`

Install D3 packages and create an SVG-based knowledge graph canvas using D3-force simulation. This is the primary visual surface of the Scholar's Desk.

## What To Do

### Step 1: Install D3 Dependencies

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
npm install d3-force d3-selection d3-zoom d3-drag
npm install -D @types/d3-force @types/d3-selection @types/d3-zoom @types/d3-drag
```

Verify `package.json` now has these in `dependencies`:
- `d3-force`
- `d3-selection`
- `d3-zoom`
- `d3-drag`

And these in `devDependencies`:
- `@types/d3-force`
- `@types/d3-selection`
- `@types/d3-zoom`
- `@types/d3-drag`

## Step 2: Create Focus Types

Create `crates/desktop/ui/src/lib/types/focus.ts`:

```typescript
// Types for Research Focus and Knowledge Graph
// Matches the Postgres schema from Phase 1 (8zj3.1, 8zj3.2)

export type FocusType = 'research' | 'investigation';
export type FocusStatus = 'active' | 'archived';
export type EngineStatus = 'active' | 'paused' | 'complete' | null;
export type KgNodeType = 'entity' | 'concept' | 'claim' | 'source' | 'event';
export type ConfidenceLevel = 'low' | 'medium' | 'high' | 'very_high';
export type ProvenanceType = 'inquiry' | 'engine' | 'user';

export interface Focus {
  id: string;
  user_id: string;
  type: FocusType;
  title: string;
  focus_statement: string | null;
  status: FocusStatus;
  engine_status: EngineStatus;
  created_at: string;  // ISO 8601
  updated_at: string;  // ISO 8601
  inquiry_ids?: string[];  // populated from inquiry_focus_links
}

export interface KgNode {
  id: string;
  focus_id: string;
  label: string;
  node_type: KgNodeType;
  display_name: string | null;
  confidence_score: number;      // 0.0 - 1.0
  confidence_level: ConfidenceLevel;
  provenance_type: ProvenanceType;
  provenance_id: string | null;
  metadata: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface KgEdge {
  id: string;
  focus_id: string;
  from_node_id: string;
  to_node_id: string;
  relationship_type: string;  // 'supports' | 'contradicts' | 'relates' | custom
  label: string | null;
  confidence_score: number;
  provenance_type: ProvenanceType;
  provenance_id: string | null;
  created_at: string;
}
```

Copy the above TypeScript **exactly** into the file.

## Step 3: Create KnowledgeGraphCanvas Component

Create `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte`:

```svelte
<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import * as d3Force from 'd3-force';
  import * as d3Selection from 'd3-selection';
  import * as d3Zoom from 'd3-zoom';
  import * as d3Drag from 'd3-drag';
  import type { KgNode, KgEdge, KgNodeType } from '../../types/focus';

  // ── Props ──
  interface Props {
    nodes: KgNode[];
    edges: KgEdge[];
    selectedNodeId: string | null;
    onSelectNode: (id: string | null) => void;
  }

  let { nodes, edges, selectedNodeId, onSelectNode }: Props = $props();

  // ── Constants ──
  const NODE_COLORS: Record<KgNodeType, string> = {
    entity: '#7AB8E6',
    concept: '#E6C97A',
    claim: '#7AE6A0',
    source: '#E67A7A',
    event: '#C97AE6',
  };

  const MIN_OPACITY = 0.3;
  const BASE_RADIUS = 8;
  const RADIUS_PER_EDGE = 2;
  const NEIGHBORHOOD_HOPS = 2;
  const DIM_OPACITY = 0.1;

  // ── Internal State ──
  let svgElement: SVGSVGElement;
  let simulation: d3Force.Simulation<SimNode, SimLink> | null = null;
  let width = $state(800);
  let height = $state(600);

  // D3 simulation node/link types
  interface SimNode extends d3Force.SimulationNodeDatum {
    id: string;
    data: KgNode;
    edgeCount: number;
  }

  interface SimLink extends d3Force.SimulationLinkDatum<SimNode> {
    id: string;
    data: KgEdge;
  }

  // ── Computed ──

  // Count edges per node for sizing
  function countEdges(nodeId: string): number {
    return edges.filter(e => e.from_node_id === nodeId || e.to_node_id === nodeId).length;
  }

  // Get N-hop neighborhood of a node
  function getNeighborhood(nodeId: string, hops: number): Set<string> {
    const visited = new Set<string>([nodeId]);
    let frontier = new Set<string>([nodeId]);

    for (let i = 0; i < hops; i++) {
      const nextFrontier = new Set<string>();
      for (const nid of frontier) {
        for (const edge of edges) {
          if (edge.from_node_id === nid && !visited.has(edge.to_node_id)) {
            nextFrontier.add(edge.to_node_id);
            visited.add(edge.to_node_id);
          }
          if (edge.to_node_id === nid && !visited.has(edge.from_node_id)) {
            nextFrontier.add(edge.from_node_id);
            visited.add(edge.from_node_id);
          }
        }
      }
      frontier = nextFrontier;
    }
    return visited;
  }

  // ── D3 Rendering ──

  function buildSimulation() {
    if (!svgElement) return;

    // Clear previous
    const svg = d3Selection.select(svgElement);
    svg.selectAll('*').remove();

    if (nodes.length === 0) return;

    // Build sim nodes and links
    const simNodes: SimNode[] = nodes.map(n => ({
      id: n.id,
      data: n,
      edgeCount: countEdges(n.id),
    }));

    const nodeMap = new Map(simNodes.map(n => [n.id, n]));

    const simLinks: SimLink[] = edges
      .filter(e => nodeMap.has(e.from_node_id) && nodeMap.has(e.to_node_id))
      .map(e => ({
        id: e.id,
        source: nodeMap.get(e.from_node_id)!,
        target: nodeMap.get(e.to_node_id)!,
        data: e,
      }));

    // Create container group for zoom/pan
    const container = svg.append('g').attr('class', 'graph-container');

    // Arrow marker
    svg.append('defs').append('marker')
      .attr('id', 'arrowhead')
      .attr('viewBox', '0 -5 10 10')
      .attr('refX', 20)
      .attr('refY', 0)
      .attr('markerWidth', 6)
      .attr('markerHeight', 6)
      .attr('orient', 'auto')
      .append('path')
      .attr('d', 'M0,-5L10,0L0,5')
      .attr('fill', 'var(--text-muted)');

    // Edge lines
    const linkGroup = container.append('g').attr('class', 'links');
    const linkElements = linkGroup.selectAll('line')
      .data(simLinks)
      .join('line')
      .attr('stroke', 'var(--text-muted)')
      .attr('stroke-width', 1.5)
      .attr('marker-end', 'url(#arrowhead)')
      .attr('opacity', (d: SimLink) => Math.max(MIN_OPACITY, d.data.confidence_score));

    // Node circles
    const nodeGroup = container.append('g').attr('class', 'nodes');
    const nodeElements = nodeGroup.selectAll('circle')
      .data(simNodes)
      .join('circle')
      .attr('r', (d: SimNode) => BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount)
      .attr('fill', (d: SimNode) => NODE_COLORS[d.data.node_type] || '#999')
      .attr('opacity', (d: SimNode) => Math.max(MIN_OPACITY, d.data.confidence_score))
      .attr('stroke', 'var(--bg-primary)')
      .attr('stroke-width', 2)
      .attr('cursor', 'pointer');

    // Node labels
    const labelGroup = container.append('g').attr('class', 'labels');
    const labelElements = labelGroup.selectAll('text')
      .data(simNodes)
      .join('text')
      .text((d: SimNode) => d.data.display_name || d.data.label)
      .attr('font-size', '11px')
      .attr('fill', 'var(--text-secondary)')
      .attr('text-anchor', 'middle')
      .attr('dy', (d: SimNode) => -(BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount) - 6)
      .attr('pointer-events', 'none');

    // Click handlers
    nodeElements.on('click', (event: MouseEvent, d: SimNode) => {
      event.stopPropagation();
      onSelectNode(d.id === selectedNodeId ? null : d.id);
    });

    svg.on('click', () => {
      onSelectNode(null);
    });

    // Drag behavior
    const dragBehavior = d3Drag.drag<SVGCircleElement, SimNode>()
      .on('start', (event, d) => {
        if (!event.active) simulation?.alphaTarget(0.3).restart();
        d.fx = d.x;
        d.fy = d.y;
      })
      .on('drag', (event, d) => {
        d.fx = event.x;
        d.fy = event.y;
      })
      .on('end', (event, d) => {
        if (!event.active) simulation?.alphaTarget(0);
        d.fx = null;
        d.fy = null;
      });

    nodeElements.call(dragBehavior as any);

    // Zoom behavior
    const zoomBehavior = d3Zoom.zoom<SVGSVGElement, unknown>()
      .scaleExtent([0.2, 4])
      .on('zoom', (event) => {
        container.attr('transform', event.transform);
      });

    svg.call(zoomBehavior as any);

    // Force simulation
    simulation = d3Force.forceSimulation(simNodes)
      .force('link', d3Force.forceLink<SimNode, SimLink>(simLinks).id(d => d.id).distance(80))
      .force('charge', d3Force.forceManyBody().strength(-200))
      .force('center', d3Force.forceCenter(width / 2, height / 2))
      .force('collision', d3Force.forceCollide<SimNode>().radius(d => BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount + 4))
      .on('tick', () => {
        linkElements
          .attr('x1', (d: SimLink) => (d.source as SimNode).x ?? 0)
          .attr('y1', (d: SimLink) => (d.source as SimNode).y ?? 0)
          .attr('x2', (d: SimLink) => (d.target as SimNode).x ?? 0)
          .attr('y2', (d: SimLink) => (d.target as SimNode).y ?? 0);

        nodeElements
          .attr('cx', (d: SimNode) => d.x ?? 0)
          .attr('cy', (d: SimNode) => d.y ?? 0);

        labelElements
          .attr('x', (d: SimNode) => d.x ?? 0)
          .attr('y', (d: SimNode) => d.y ?? 0);
      });

    // Apply neighborhood highlighting
    updateHighlighting(linkElements, nodeElements, labelElements);
  }

  function updateHighlighting(
    linkElements: d3Selection.Selection<SVGLineElement, SimLink, SVGGElement, unknown>,
    nodeElements: d3Selection.Selection<SVGCircleElement, SimNode, SVGGElement, unknown>,
    labelElements: d3Selection.Selection<SVGTextElement, SimNode, SVGGElement, unknown>,
  ) {
    if (!selectedNodeId) {
      // No selection — show all at their natural opacity
      nodeElements.attr('opacity', (d: SimNode) => Math.max(MIN_OPACITY, d.data.confidence_score));
      linkElements.attr('opacity', (d: SimLink) => Math.max(MIN_OPACITY, d.data.confidence_score));
      labelElements.attr('opacity', 1);
      return;
    }

    const neighborhood = getNeighborhood(selectedNodeId, NEIGHBORHOOD_HOPS);

    nodeElements.attr('opacity', (d: SimNode) =>
      neighborhood.has(d.id)
        ? Math.max(MIN_OPACITY, d.data.confidence_score)
        : DIM_OPACITY
    );

    linkElements.attr('opacity', (d: SimLink) => {
      const sourceId = typeof d.source === 'object' ? (d.source as SimNode).id : d.source;
      const targetId = typeof d.target === 'object' ? (d.target as SimNode).id : d.target;
      return neighborhood.has(sourceId as string) && neighborhood.has(targetId as string)
        ? Math.max(MIN_OPACITY, d.data.confidence_score)
        : DIM_OPACITY;
    });

    labelElements.attr('opacity', (d: SimNode) =>
      neighborhood.has(d.id) ? 1 : DIM_OPACITY
    );

    // Highlight selected node with a ring
    nodeElements.attr('stroke', (d: SimNode) =>
      d.id === selectedNodeId ? 'var(--accent-primary)' : 'var(--bg-primary)'
    ).attr('stroke-width', (d: SimNode) =>
      d.id === selectedNodeId ? 3 : 2
    );
  }

  // Resize observer
  let resizeObserver: ResizeObserver | null = null;

  onMount(() => {
    if (svgElement?.parentElement) {
      width = svgElement.parentElement.clientWidth;
      height = svgElement.parentElement.clientHeight;
    }
    buildSimulation();

    resizeObserver = new ResizeObserver((entries) => {
      for (const entry of entries) {
        width = entry.contentRect.width;
        height = entry.contentRect.height;
      }
    });

    if (svgElement?.parentElement) {
      resizeObserver.observe(svgElement.parentElement);
    }
  });

  onDestroy(() => {
    simulation?.stop();
    resizeObserver?.disconnect();
  });

  // React to prop changes
  $effect(() => {
    // Track dependencies
    void nodes;
    void edges;
    buildSimulation();
  });

  // React to selection changes (re-highlight without rebuilding)
  $effect(() => {
    void selectedNodeId;
    if (!svgElement) return;
    const svg = d3Selection.select(svgElement);
    const linkElements = svg.selectAll<SVGLineElement, SimLink>('.links line');
    const nodeElements = svg.selectAll<SVGCircleElement, SimNode>('.nodes circle');
    const labelElements = svg.selectAll<SVGTextElement, SimNode>('.labels text');
    if (!linkElements.empty()) {
      updateHighlighting(linkElements, nodeElements, labelElements);
    }
  });
</script>

<div class="kg-canvas">
  <svg bind:this={svgElement} {width} {height}>
  </svg>
  {#if nodes.length === 0}
    <div class="kg-empty">
      <p class="kg-empty-title">No knowledge yet</p>
      <p class="kg-empty-hint">Start an inquiry to build your knowledge graph.</p>
    </div>
  {/if}
</div>

<style>
  .kg-canvas {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-primary);
  }

  .kg-canvas svg {
    display: block;
    width: 100%;
    height: 100%;
  }

  .kg-empty {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    pointer-events: none;
  }

  .kg-empty-title {
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-secondary);
    margin: 0 0 6px;
  }

  .kg-empty-hint {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }
</style>
```

## What NOT to Do

- Do NOT use `<canvas>` — use SVG (needed for CSS variable theming and DOM events)
- Do NOT import the entire `d3` bundle — import only `d3-force`, `d3-selection`, `d3-zoom`, `d3-drag`
- Do NOT use Svelte each blocks for rendering nodes — D3 manages the DOM directly inside the SVG
- Do NOT make the graph show a global view by default — it shows all nodes initially but highlights only the 2-hop neighborhood when a node is selected
- Do NOT hard-code width/height — use ResizeObserver to fill the parent container
- Do NOT use `$state` for D3 simulation data — D3 manages its own data binding
- Do NOT make opacity binary (visible/invisible) — use 4-level confidence encoding with `MIN_OPACITY = 0.3` floor
- Do NOT put node type labels inside circles — use text elements positioned above nodes

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui

# Check d3 packages installed
grep "d3-force" package.json
grep "d3-selection" package.json
grep "d3-zoom" package.json
grep "d3-drag" package.json

# Check files exist
test -f src/lib/types/focus.ts && echo "focus types OK"
test -f src/lib/components/focus/KnowledgeGraphCanvas.svelte && echo "canvas OK"

# Type check
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
