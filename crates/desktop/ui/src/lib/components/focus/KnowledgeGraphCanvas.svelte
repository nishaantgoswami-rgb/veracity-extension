<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import * as d3Force from 'd3-force';
  import * as d3Selection from 'd3-selection';
  import * as d3Zoom from 'd3-zoom';
  import * as d3Drag from 'd3-drag';
  import type { KgNode, KgEdge, KgNodeType } from '../../types/focus';
  import { detectGaps, type GhostNode } from '../../utils/gapDetection';

  // ── Props ──
  interface Props {
    nodes: KgNode[];
    edges: KgEdge[];
    selectedNodeId: string | null;
    onSelectNode: (id: string | null) => void;
    onInvestigateGap?: (question: string) => void;
    onRequestAddNode?: () => void;
    linkedInquiries?: { id: string; title: string }[];
    highlightedInquiryIds?: Set<string>;
    onToggleInquiryHighlight?: (inquiryId: string) => void;
    onClearInquiryHighlights?: () => void;
  }

  let {
    nodes,
    edges,
    selectedNodeId,
    onSelectNode,
    onInvestigateGap,
    onRequestAddNode,
    linkedInquiries,
    highlightedInquiryIds,
    onToggleInquiryHighlight,
    onClearInquiryHighlights,
  }: Props = $props();

  // ── Constants ──
  const NODE_COLORS: Record<KgNodeType, string> = {
    entity: '#7AB8E6',
    concept: '#E6C97A',
    claim: '#7AE6A0',
    source: '#E67A7A',
    event: '#C97AE6',
  };

  // ── Freshness pulse ──
  function nodeFreshness(updatedAt: string | number): number {
    const WINDOW_MS = 30 * 60 * 1000; // 30 minutes
    const now = Date.now();
    const updated = typeof updatedAt === 'string' ? new Date(updatedAt).getTime() : updatedAt;
    const age = now - updated;
    if (age >= WINDOW_MS) return 0;
    return 1 - (age / WINDOW_MS); // 1.0 = just changed, 0.0 = 30min old
  }

  /** Strip markdown bold markers and trailing ellipsis. */
  function cleanLabel(text: string): string {
    return text.replace(/\*\*/g, '').replace(/\s*\.\.\.$/, '').trim();
  }

  /** Truncate to max chars, breaking at word boundary. */
  function truncateLabel(text: string, max: number): string {
    if (text.length <= max) return text;
    const cut = text.lastIndexOf(' ', max);
    return (cut > max * 0.4 ? text.slice(0, cut) : text.slice(0, max)) + '...';
  }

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

  // ── Ghost nodes (gap suggestions) ──
  let ghostNodes = $derived(detectGaps(nodes, edges, 5));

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

    // Edge freshness pulse overlays (on top of base lines, behind nodes)
    const freshLinks = simLinks.filter(d => nodeFreshness(d.data.created_at) > 0);
    const edgePulseGroup = container.append('g').attr('class', 'edge-pulses');
    const edgePulseElements = edgePulseGroup.selectAll('line')
      .data(freshLinks)
      .join('line')
      .attr('stroke', 'var(--accent-primary)')
      .attr('stroke-width', 2)
      .attr('class', 'edge-pulse')
      .attr('pointer-events', 'none')
      .style('--pulse-opacity', (d: SimLink) => String(nodeFreshness(d.data.created_at) * 0.4));

    // Node freshness pulse rings (rendered before node circles so they appear behind)
    const freshNodes = simNodes.filter(d => nodeFreshness(d.data.updated_at) > 0);
    const freshnessPulseGroup = container.append('g').attr('class', 'freshness-pulses');
    const freshnessPulseElements = freshnessPulseGroup.selectAll('circle')
      .data(freshNodes)
      .join('circle')
      .attr('r', (d: SimNode) => BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount + 6)
      .attr('fill', 'none')
      .attr('stroke', 'var(--accent-primary)')
      .attr('stroke-width', 1.5)
      .attr('class', 'node-pulse')
      .attr('pointer-events', 'none')
      .style('--pulse-opacity', (d: SimNode) => String(nodeFreshness(d.data.updated_at) * 0.6))
      .style('--pulse-scale', (d: SimNode) => String(1 + nodeFreshness(d.data.updated_at) * 0.15));

    // Node circles
    const nodeGroup = container.append('g').attr('class', 'nodes');
    const nodeElements = nodeGroup.selectAll('circle')
      .data(simNodes)
      .join('circle')
      .attr('r', (d: SimNode) => BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount)
      .attr('fill', (d: SimNode) => NODE_COLORS[d.data.node_type] || 'var(--text-muted)')
      .attr('opacity', (d: SimNode) => Math.max(MIN_OPACITY, d.data.confidence_score))
      .attr('stroke', 'var(--bg-primary)')
      .attr('stroke-width', 2)
      .attr('cursor', 'pointer');

    // Tooltip on hover — show full label text
    nodeElements.append('title')
      .text((d: SimNode) => cleanLabel(d.data.label));

    // Needs-review pulse rings (engine nodes without reviewed flag)
    const pulseGroup = container.append('g').attr('class', 'pulse-rings');
    const pulseElements = pulseGroup.selectAll('circle')
      .data(simNodes.filter(d => d.data.provenance_type === 'engine' && !d.data.metadata?.reviewed))
      .join('circle')
      .attr('r', (d: SimNode) => BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount + 3)
      .attr('fill', 'none')
      .attr('stroke', 'var(--accent-warning)')
      .attr('stroke-width', 2)
      .attr('class', 'needs-review-pulse');

    // Engine marker gear icons (only for unreviewed engine nodes)
    const gearGroup = container.append('g').attr('class', 'engine-markers');
    const gearElements = gearGroup.selectAll('g')
      .data(simNodes.filter(d => d.data.provenance_type === 'engine' && !d.data.metadata?.reviewed))
      .join('g')
      .attr('class', 'engine-marker');

    gearElements.append('path')
      .attr('d', 'M5 1.5L6 0h-2l1 1.5zm0 7L4 10h2L5 8.5zM1.5 5L0 4v2l1.5-1zm7 0L10 6V4L8.5 5zM2.5 2.5L1 1.5.3 2.8l1.5 1zM7.5 7.5L9 8.5l.7-1.3-1.5-1zM2.5 7.5l-1.2.7L2 9.5l1-1.5zM7.5 2.5l1.2-.7L8 .5 7 2z')
      .attr('fill', 'var(--text-muted)');

    gearElements.append('circle')
      .attr('cx', 5)
      .attr('cy', 5)
      .attr('r', 2)
      .attr('fill', 'none')
      .attr('stroke', 'var(--text-muted)')
      .attr('stroke-width', 0.5);

    // Node labels — cleaned and truncated
    const labelGroup = container.append('g').attr('class', 'labels');
    const labelElements = labelGroup.selectAll('text')
      .data(simNodes)
      .join('text')
      .text((d: SimNode) => truncateLabel(cleanLabel(d.data.display_name || d.data.label), 50))
      .attr('font-size', '11px')
      .attr('fill', 'var(--text-secondary)')
      .attr('text-anchor', 'middle')
      .attr('dy', (d: SimNode) => -(BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount) - 6)
      .attr('pointer-events', 'none');

    // Ghost nodes (gap suggestions) - positioned after simulation stabilizes
    const ghostGroup = container.append('g').attr('class', 'ghost-nodes');
    const ghostElements: d3Selection.Selection<SVGGElement, GhostNode, SVGGElement, unknown>[] = [];

    for (const ghost of ghostNodes) {
      const ghostG = ghostGroup.append('g')
        .attr('class', 'ghost-node')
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

      ghostElements.push(ghostG);
    }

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

        pulseElements
          .attr('cx', (d: SimNode) => d.x ?? 0)
          .attr('cy', (d: SimNode) => d.y ?? 0);

        freshnessPulseElements
          .attr('cx', (d: SimNode) => d.x ?? 0)
          .attr('cy', (d: SimNode) => d.y ?? 0);

        edgePulseElements
          .attr('x1', (d: SimLink) => (d.source as SimNode).x ?? 0)
          .attr('y1', (d: SimLink) => (d.source as SimNode).y ?? 0)
          .attr('x2', (d: SimLink) => (d.target as SimNode).x ?? 0)
          .attr('y2', (d: SimLink) => (d.target as SimNode).y ?? 0);

        gearElements
          .attr('transform', (d: SimNode) => {
            const r = BASE_RADIUS + RADIUS_PER_EDGE * d.edgeCount;
            const gx = (d.x ?? 0) + r * 0.6 - 5;
            const gy = (d.y ?? 0) - r * 0.6 - 5;
            return `translate(${gx}, ${gy})`;
          });
      })
      .on('end', () => {
        // Position ghost nodes near their related nodes after simulation stabilizes
        if (ghostElements.length > 0 && simNodes.length > 0) {
          for (let i = 0; i < ghostNodes.length; i++) {
            const ghost = ghostNodes[i];
            const ghostEl = ghostElements[i];
            if (!ghostEl) continue;

            const relatedSimNodes = simNodes.filter(sn => ghost.related_node_ids.includes(sn.id));
            let gx = width / 2;
            let gy = height / 2;

            if (relatedSimNodes.length > 0) {
              gx = relatedSimNodes.reduce((s, n) => s + (n.x ?? width / 2), 0) / relatedSimNodes.length + 30;
              gy = relatedSimNodes.reduce((s, n) => s + (n.y ?? height / 2), 0) / relatedSimNodes.length + 30;
            }

            ghostEl.attr('transform', `translate(${gx}, ${gy})`);
          }
        }
      });

    // Apply neighborhood highlighting
    updateHighlighting(linkElements, nodeElements, labelElements);
  }

  function updateHighlighting(
    linkElements: d3Selection.Selection<SVGLineElement, SimLink, SVGGElement, unknown>,
    nodeElements: d3Selection.Selection<SVGCircleElement, SimNode, SVGGElement, unknown>,
    labelElements: d3Selection.Selection<SVGTextElement, SimNode, SVGGElement, unknown>,
  ) {
    // Priority: inquiry highlight > node selection > default
    const inquiryFilterActive = highlightedInquiryIds && highlightedInquiryIds.size > 0;

    if (inquiryFilterActive) {
      const matchingNodeIds = new Set(
        nodes
          .filter(n => n.provenance_id != null && highlightedInquiryIds!.has(n.provenance_id))
          .map(n => n.id),
      );

      nodeElements
        .attr('opacity', (d: SimNode) =>
          matchingNodeIds.has(d.id) ? Math.max(MIN_OPACITY, d.data.confidence_score) : 0.1,
        )
        .attr('stroke', (d: SimNode) =>
          matchingNodeIds.has(d.id) ? 'var(--accent-primary)' : 'var(--bg-primary)',
        )
        .attr('stroke-width', (d: SimNode) => (matchingNodeIds.has(d.id) ? 2.5 : 1));

      linkElements.attr('opacity', (d: SimLink) => {
        const sId = typeof d.source === 'object' ? (d.source as SimNode).id : d.source;
        const tId = typeof d.target === 'object' ? (d.target as SimNode).id : d.target;
        return matchingNodeIds.has(sId as string) && matchingNodeIds.has(tId as string) ? 0.6 : 0.05;
      });

      labelElements.attr('opacity', (d: SimNode) => (matchingNodeIds.has(d.id) ? 1 : 0.1));
      return;
    }

    if (!selectedNodeId) {
      // No selection — show all at their natural opacity
      nodeElements
        .attr('opacity', (d: SimNode) => Math.max(MIN_OPACITY, d.data.confidence_score))
        .attr('stroke', 'var(--bg-primary)')
        .attr('stroke-width', 2);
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

  // React to inquiry highlight changes (re-highlight without rebuilding)
  $effect(() => {
    void highlightedInquiryIds;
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
  {#if linkedInquiries && linkedInquiries.length > 0}
    <div class="kg-toolbar">
      <span class="kg-toolbar-label">Highlight by inquiry:</span>
      <div class="kg-inquiry-chips">
        {#each linkedInquiries as inquiry}
          <button
            class="kg-inquiry-chip"
            class:active={highlightedInquiryIds?.has(inquiry.id)}
            onclick={() => onToggleInquiryHighlight?.(inquiry.id)}
          >
            {inquiry.title}
          </button>
        {/each}
      </div>
      {#if highlightedInquiryIds && highlightedInquiryIds.size > 0}
        <button class="kg-clear-filter-btn" onclick={() => onClearInquiryHighlights?.()}>
          Clear
        </button>
      {/if}
    </div>
  {/if}
  {#if nodes.length === 0}
    <div class="kg-empty">
      <p class="kg-empty-title">No knowledge yet</p>
      <p class="kg-empty-hint">Start an inquiry to build your knowledge graph.</p>
      {#if onRequestAddNode}
        <button class="kg-empty-add-btn" onclick={onRequestAddNode}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
            <line x1="12" y1="5" x2="12" y2="19"/>
            <line x1="5" y1="12" x2="19" y2="12"/>
          </svg>
          Add node manually
        </button>
      {/if}
    </div>
  {/if}
  {#if onRequestAddNode && nodes.length > 0}
    <button class="kg-add-fab" onclick={onRequestAddNode} title="Add node">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round">
        <line x1="12" y1="5" x2="12" y2="19"/>
        <line x1="5" y1="12" x2="19" y2="12"/>
      </svg>
    </button>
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

  .kg-empty-add-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 12px;
    padding: 8px 16px;
    border: 1px dashed var(--glass-border);
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.8rem;
    cursor: pointer;
    pointer-events: auto;
    transition: all 0.15s;
  }

  .kg-empty-add-btn:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 8%, transparent);
  }

  .kg-add-fab {
    position: absolute;
    bottom: 16px;
    right: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 36px;
    border: 1px solid var(--glass-border);
    border-radius: 50%;
    background: var(--bg-secondary);
    color: var(--text-muted);
    cursor: pointer;
    z-index: 10;
    transition: all 0.15s;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.2);
  }

  .kg-add-fab:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 10%, transparent);
    transform: scale(1.1);
  }

  .kg-toolbar {
    position: absolute;
    top: 8px;
    left: 8px;
    right: 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    background: var(--glass-bg-dark);
    backdrop-filter: blur(8px);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    z-index: 10;
    flex-wrap: wrap;
  }

  .kg-toolbar-label {
    font-size: 0.72rem;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    white-space: nowrap;
  }

  .kg-inquiry-chips {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
    flex: 1;
  }

  .kg-inquiry-chip {
    font-size: 0.72rem;
    padding: 3px 8px;
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    background: transparent;
    color: var(--text-tertiary);
    cursor: pointer;
    transition: all 0.15s;
    white-space: nowrap;
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .kg-inquiry-chip:hover {
    border-color: var(--glass-border-hover);
    color: var(--text-secondary);
  }

  .kg-inquiry-chip.active {
    background: var(--glass-border-hover);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .kg-clear-filter-btn {
    font-size: 0.68rem;
    padding: 3px 8px;
    border: none;
    border-radius: 4px;
    background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
    color: var(--accent-danger);
    cursor: pointer;
    transition: background 0.12s;
  }

  .kg-clear-filter-btn:hover {
    background: color-mix(in srgb, var(--accent-danger) 20%, transparent);
  }

  .kg-canvas svg :global(.needs-review-pulse) {
    animation: review-pulse 2s ease-in-out infinite;
  }

  @keyframes review-pulse {
    0%, 100% { opacity: 0.3; stroke-width: 1; }
    50% { opacity: 0.9; stroke-width: 3; }
  }

  .kg-canvas svg :global(.engine-marker) {
    pointer-events: none;
  }

  /* ── Graph pulse: recently-updated nodes ── */
  .kg-canvas svg :global(.node-pulse) {
    opacity: var(--pulse-opacity, 0.4);
    animation: graph-pulse 3s ease-in-out infinite;
    pointer-events: none;
  }

  @keyframes graph-pulse {
    0%, 100% {
      opacity: calc(var(--pulse-opacity, 0.4) * 0.3);
      r: calc(var(--base-r, 20) + 4px);
    }
    50% {
      opacity: var(--pulse-opacity, 0.4);
      r: calc(var(--base-r, 20) + 8px);
    }
  }

  /* Fallback: use transform if r animation not supported */
  @supports not (r: 1px) {
    @keyframes graph-pulse {
      0%, 100% {
        opacity: calc(var(--pulse-opacity, 0.4) * 0.3);
        transform: scale(1);
      }
      50% {
        opacity: var(--pulse-opacity, 0.4);
        transform: scale(var(--pulse-scale, 1.1));
      }
    }

    .kg-canvas svg :global(.node-pulse) {
      transform-origin: center;
      transform-box: fill-box;
    }
  }

  /* Edge freshness pulse */
  .kg-canvas svg :global(.edge-pulse) {
    opacity: var(--pulse-opacity, 0.3);
    animation: edge-glow 3s ease-in-out infinite;
    pointer-events: none;
  }

  @keyframes edge-glow {
    0%, 100% { opacity: calc(var(--pulse-opacity, 0.3) * 0.2); }
    50% { opacity: var(--pulse-opacity, 0.3); }
  }
</style>
