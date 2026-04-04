<script lang="ts">
  import { onMount } from 'svelte';
  import * as d3 from 'd3-force';
  import { zoom as d3zoom } from 'd3-zoom';
  import { select } from 'd3-selection';

  // ── Types ────────────────────────────────────────────────────
  interface ProvenanceNode {
    id: string;
    url: string;
    title: string;
    source_type: string;
    is_primary: boolean;
    published_date: string | null;
    depth: number;
    excerpt: string;
    credibility_indicators: Record<string, unknown>;
  }

  interface ProvenanceEdge {
    source_id: string;
    target_id: string;
    relationship: string;
    excerpt: string;
    confidence: number;
  }

  interface ConvergencePoint {
    node_id: string;
    incoming_paths: number;
    significance: string;
  }

  interface ProvenanceDAG {
    claim_id: string;
    claim_text: string;
    nodes: ProvenanceNode[];
    edges: ProvenanceEdge[];
    root_nodes: string[];
    convergence_points: ConvergencePoint[];
    dead_ends: string[];
    max_depth: number;
  }

  interface SimNode extends ProvenanceNode {
    x: number;
    y: number;
    vx: number;
    vy: number;
    fx: number | null;
    fy: number | null;
  }

  interface SimLink {
    source: SimNode;
    target: SimNode;
    relationship: string;
    excerpt: string;
    confidence: number;
  }

  interface Props {
    dag: ProvenanceDAG | null;
    loading?: boolean;
    onNodeClick?: (node: ProvenanceNode) => void;
    onTraceDeeper?: (nodeId: string) => void;
  }

  // ── Props ────────────────────────────────────────────────────
  let { dag, loading = false, onNodeClick, onTraceDeeper }: Props = $props();

  // ── Constants ────────────────────────────────────────────────
  const NODE_W = 160;
  const NODE_H = 52;
  const NODE_RX = 8;

  const SOURCE_COLORS: Record<string, string> = {
    government: '#22c55e',
    academic: '#22c55e',
    data_repository: '#22c55e',
    wire_service: '#3b82f6',
    news: '#a3a3a3',
    press_release: '#a3a3a3',
    legal: '#a3a3a3',
    blog: '#f59e0b',
    opinion: '#f59e0b',
    social_media: '#ef4444',
    other: '#6b7280',
  };

  function nodeColor(node: ProvenanceNode): string {
    if (dag?.dead_ends?.includes(node.id)) return '#6b7280';
    return SOURCE_COLORS[node.source_type] ?? '#6b7280';
  }

  function nodeOpacity(depth: number): number {
    return Math.max(0.5, 1.0 - depth * 0.1);
  }

  function formatDomain(url: string): string {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; }
  }

  function truncate(str: string, max: number): string {
    return str.length > max ? str.slice(0, max - 1) + '…' : str;
  }

  // ── State ────────────────────────────────────────────────────
  let svgEl = $state<SVGSVGElement | undefined>(undefined);
  let containerEl = $state<HTMLDivElement | undefined>(undefined);
  let simNodes = $state<SimNode[]>([]);
  let simLinks = $state<SimLink[]>([]);
  let transform = $state({ x: 0, y: 0, k: 1 });
  let tooltip = $state<{ visible: boolean; x: number; y: number; content: string }>({
    visible: false, x: 0, y: 0, content: '',
  });
  let width = $state(800);
  let height = $state(500);

  // ── Convergence map ─────────────────────────────────────────
  let convergenceMap = $derived(
    new Map((dag?.convergence_points ?? []).map(cp => [cp.node_id, cp]))
  );

  // ── Run simulation ───────────────────────────────────────────
  $effect(() => {
    if (!dag || dag.nodes.length === 0) {
      simNodes = [];
      simLinks = [];
      return;
    }

    const maxDepth = dag.max_depth || 1;
    const nodeMap = new Map<string, SimNode>();

    // Build sim nodes
    const nodes: SimNode[] = dag.nodes.map(n => {
      const sn: SimNode = {
        ...n,
        x: width / 2 + (Math.random() - 0.5) * 200,
        y: (n.depth / maxDepth) * (height * 0.8) + height * 0.1,
        vx: 0, vy: 0, fx: null, fy: null,
      };
      nodeMap.set(n.id, sn);
      return sn;
    });

    // Build sim links (only valid pairs)
    const links: SimLink[] = dag.edges.flatMap(e => {
      const src = nodeMap.get(e.source_id);
      const tgt = nodeMap.get(e.target_id);
      if (!src || !tgt) return [];
      return [{
        source: src,
        target: tgt,
        relationship: e.relationship,
        excerpt: e.excerpt,
        confidence: e.confidence,
      }];
    });

    const sim = d3.forceSimulation<SimNode>(nodes)
      .force('link', d3.forceLink<SimNode, SimLink>(links).id(n => n.id).distance(120).strength(0.4))
      .force('charge', d3.forceManyBody().strength(-300))
      .force('collide', d3.forceCollide(90))
      .force('x', d3.forceX(width / 2).strength(0.05))
      .force('y', d3.forceY<SimNode>(n => {
        const depthFraction = maxDepth > 0 ? n.depth / maxDepth : 0;
        return height * 0.1 + depthFraction * height * 0.8;
      }).strength(0.6));

    // Run to convergence synchronously then stop
    sim.tick(200);
    simNodes = [...nodes];
    simLinks = [...links];
    sim.stop();

    return () => sim.stop();
  });

  // ── Setup zoom ───────────────────────────────────────────────
  $effect(() => {
    const el = svgEl;
    if (!el) return;

    const zoomer = d3zoom<SVGSVGElement, unknown>()
      .scaleExtent([0.2, 3])
      .on('zoom', (event) => {
        const t = event.transform;
        transform = { x: t.x, y: t.y, k: t.k };
      });

    select<SVGSVGElement, unknown>(el).call(zoomer);

    return () => {
      select<SVGSVGElement, unknown>(el).on('.zoom', null);
    };
  });

  // ── Measure container ────────────────────────────────────────
  onMount(() => {
    if (!containerEl) return;
    const ro = new ResizeObserver(entries => {
      const rect = entries[0].contentRect;
      width = rect.width || 800;
      height = rect.height || 500;
    });
    ro.observe(containerEl);
    const rect = containerEl.getBoundingClientRect();
    width = rect.width || 800;
    height = rect.height || 500;
    return () => ro.disconnect();
  });

  // ── Edge path (cubic bezier) ─────────────────────────────────
  function edgePath(link: SimLink): string {
    const sx = link.source.x, sy = link.source.y;
    const tx = link.target.x, ty = link.target.y;
    const mx = (sx + tx) / 2;
    const my = (sy + ty) / 2;
    const dx = tx - sx, dy = ty - sy;
    const len = Math.sqrt(dx * dx + dy * dy) || 1;
    const ox = -dy / len * 30, oy = dx / len * 30;
    return `M ${sx} ${sy} Q ${mx + ox} ${my + oy} ${tx} ${ty}`;
  }

  // ── Tooltip helpers ──────────────────────────────────────────
  function showNodeTooltip(e: MouseEvent, node: ProvenanceNode) {
    const date = node.published_date ? ` · ${node.published_date}` : '';
    tooltip = {
      visible: true,
      x: e.clientX + 12,
      y: e.clientY - 8,
      content: `${node.title}\n${formatDomain(node.url)}${date}`,
    };
  }

  function showEdgeTooltip(e: MouseEvent, link: SimLink) {
    const excerpt = link.excerpt ? truncate(link.excerpt, 120) : link.relationship;
    tooltip = { visible: true, x: e.clientX + 12, y: e.clientY - 8, content: excerpt };
  }

  function hideTooltip() {
    tooltip = { ...tooltip, visible: false };
  }
</script>

<div class="pe" bind:this={containerEl}>
  {#if loading}
    <div class="pe-state">
      <span class="pe-dots" aria-label="Loading">Tracing provenance<span class="dots"></span></span>
    </div>
  {:else if !dag || dag.nodes.length === 0}
    <div class="pe-state">
      <p class="pe-hint">No provenance data. Select a claim to trace.</p>
    </div>
  {:else}
    <svg
      bind:this={svgEl}
      class="pe-svg"
      {width}
      {height}
      role="img"
      aria-label="Provenance DAG for: {dag.claim_text}"
    >
      <defs>
        <marker id="arrowhead" markerWidth="8" markerHeight="8" refX="6" refY="3" orient="auto">
          <path d="M0,0 L0,6 L8,3 z" fill="rgba(255,255,255,0.35)" />
        </marker>
      </defs>

      <g transform="translate({transform.x},{transform.y}) scale({transform.k})">
        <!-- Edges -->
        {#each simLinks as link (`${link.source.id}-${link.target.id}`)}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <path
            role="presentation"
            class="pe-edge"
            d={edgePath(link)}
            marker-end="url(#arrowhead)"
            style="opacity: {link.confidence ?? 0.7}"
            onmouseenter={(e) => showEdgeTooltip(e, link)}
            onmouseleave={hideTooltip}
          />
        {/each}

        <!-- Nodes -->
        {#each simNodes as node (node.id)}
          {@const color = nodeColor(node)}
          {@const opacity = nodeOpacity(node.depth)}
          {@const isDead = dag.dead_ends?.includes(node.id)}
          {@const convergence = convergenceMap.get(node.id)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <g
            class="pe-node"
            style="opacity: {opacity}"
            transform="translate({node.x - NODE_W / 2},{node.y - NODE_H / 2})"
            onclick={() => onNodeClick?.(node)}
            onmouseenter={(e) => showNodeTooltip(e, node)}
            onmouseleave={hideTooltip}
          >
            <rect
              width={NODE_W}
              height={NODE_H}
              rx={NODE_RX}
              ry={NODE_RX}
              class="pe-node-rect"
              class:dead={isDead}
              style="--node-color: {color}"
            />
            <!-- Color dot -->
            <circle cx="14" cy="16" r="5" fill={color} />
            <!-- Title -->
            <text class="pe-node-title" x="26" y="20">{truncate(node.title, 18)}</text>
            <!-- Domain -->
            <text class="pe-node-domain" x="26" y="36">{truncate(formatDomain(node.url), 22)}</text>
            <!-- Primary badge -->
            {#if node.is_primary}
              <rect x={NODE_W - 46} y="4" width="42" height="14" rx="3" fill="rgba(63,185,80,0.18)" />
              <text class="pe-badge-text pe-badge-primary" x={NODE_W - 25} y="14">PRIMARY</text>
            {/if}
            <!-- Convergence badge -->
            {#if convergence}
              <circle cx={NODE_W - 6} cy={NODE_H - 6} r="9" fill="#f97316" />
              <text class="pe-badge-text pe-badge-conv" x={NODE_W - 6} y={NODE_H - 3}>
                {convergence.incoming_paths}
              </text>
            {/if}
            <!-- Trace deeper button -->
            {#if onTraceDeeper}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <g
                class="pe-deeper"
                transform="translate({NODE_W - 22},{NODE_H - 18})"
                onclick={(e) => { e.stopPropagation(); onTraceDeeper?.(node.id); }}
              >
                <rect width="18" height="14" rx="3" fill="rgba(255,255,255,0.07)" />
                <text class="pe-deeper-text" x="9" y="10">+</text>
              </g>
            {/if}
          </g>
        {/each}
      </g>
    </svg>

    <!-- Tooltip -->
    {#if tooltip.visible}
      <div
        class="pe-tooltip"
        style="left: {tooltip.x}px; top: {tooltip.y}px"
        role="tooltip"
      >
        {#each tooltip.content.split('\n') as line}
          <span>{line}</span>
        {/each}
      </div>
    {/if}

    <!-- Legend -->
    <div class="pe-legend">
      {#each [
        { label: 'Gov / Academic / Data', color: '#22c55e' },
        { label: 'Wire service', color: '#3b82f6' },
        { label: 'News / Press', color: '#a3a3a3' },
        { label: 'Blog / Opinion', color: '#f59e0b' },
        { label: 'Social media', color: '#ef4444' },
        { label: 'Other', color: '#6b7280' },
      ] as item}
        <span class="pe-legend-item">
          <span class="pe-legend-dot" style="background: {item.color}"></span>
          {item.label}
        </span>
      {/each}
    </div>
  {/if}
</div>

<style>
  .pe {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 320px;
    background: var(--bg-primary, #121212);
    border-radius: 10px;
    overflow: hidden;
  }

  /* ── Empty / loading states ── */
  .pe-state {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .pe-hint {
    font-size: 0.85rem;
    color: var(--text-muted, #666);
    margin: 0;
  }

  .pe-dots {
    font-size: 0.85rem;
    color: var(--text-secondary, #b4b4b4);
  }

  .dots::after {
    content: '';
    animation: dotpulse 1.4s steps(4, end) infinite;
  }

  @keyframes dotpulse {
    0%   { content: ''; }
    25%  { content: '.'; }
    50%  { content: '..'; }
    75%  { content: '...'; }
    100% { content: ''; }
  }

  /* ── SVG canvas ── */
  .pe-svg {
    display: block;
    cursor: grab;
  }

  .pe-svg:active {
    cursor: grabbing;
  }

  /* ── Edges ── */
  .pe-edge {
    fill: none;
    stroke: rgba(255, 255, 255, 0.22);
    stroke-width: 1.5;
    cursor: pointer;
    transition: stroke 0.15s;
  }

  .pe-edge:hover {
    stroke: rgba(255, 255, 255, 0.55);
    stroke-width: 2;
  }

  /* ── Node rect ── */
  .pe-node {
    cursor: pointer;
  }

  .pe-node-rect {
    fill: var(--bg-secondary, #181818);
    stroke: var(--node-color, #6b7280);
    stroke-width: 1.5;
    transition: fill 0.15s;
  }

  .pe-node:hover .pe-node-rect {
    fill: var(--bg-hover, #282828);
    stroke-width: 2;
  }

  .pe-node-rect.dead {
    stroke-dasharray: 5 3;
    stroke: #dc2626;
  }

  /* ── Node text ── */
  .pe-node-title {
    font-family: inherit;
    font-size: 11px;
    font-weight: 600;
    fill: var(--text-primary, #ececec);
    dominant-baseline: middle;
    pointer-events: none;
  }

  .pe-node-domain {
    font-family: inherit;
    font-size: 9.5px;
    fill: var(--text-muted, #666);
    dominant-baseline: middle;
    pointer-events: none;
  }

  /* ── Badges ── */
  .pe-badge-text {
    font-family: inherit;
    font-size: 7px;
    font-weight: 700;
    text-anchor: middle;
    dominant-baseline: middle;
    pointer-events: none;
    letter-spacing: 0.04em;
  }

  .pe-badge-primary {
    fill: var(--provenance-high, #3fb950);
  }

  .pe-badge-conv {
    fill: #fff;
    font-size: 8px;
    font-weight: 700;
  }

  /* ── Trace deeper button ── */
  .pe-deeper {
    cursor: pointer;
    opacity: 0;
    transition: opacity 0.15s;
  }

  .pe-node:hover .pe-deeper {
    opacity: 1;
  }

  .pe-deeper-text {
    font-family: inherit;
    font-size: 11px;
    font-weight: 700;
    fill: var(--text-secondary, #b4b4b4);
    text-anchor: middle;
    dominant-baseline: middle;
    pointer-events: none;
  }

  /* ── Tooltip ── */
  .pe-tooltip {
    position: fixed;
    max-width: 280px;
    padding: 8px 12px;
    background: var(--bg-elevated, #1e1e1e);
    border: 1px solid var(--glass-border, rgba(255,255,255,0.1));
    border-radius: 6px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    pointer-events: none;
    z-index: 100;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
  }

  .pe-tooltip span {
    font-size: 0.75rem;
    color: var(--text-secondary, #b4b4b4);
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-all;
  }

  .pe-tooltip span:first-child {
    color: var(--text-primary, #ececec);
    font-weight: 500;
  }

  /* ── Legend ── */
  .pe-legend {
    position: absolute;
    bottom: 12px;
    left: 12px;
    display: flex;
    flex-wrap: wrap;
    gap: 8px 14px;
    padding: 8px 12px;
    background: var(--glass-bg, rgba(14,14,14,0.78));
    border: 1px solid var(--glass-border, rgba(255,255,255,0.1));
    border-radius: 8px;
    backdrop-filter: blur(8px);
  }

  .pe-legend-item {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 0.68rem;
    color: var(--text-tertiary, #8a8a8a);
    white-space: nowrap;
  }

  .pe-legend-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }
</style>
