<script lang="ts">
  import type { KgNode, KgEdge, EngineActivity, KgNodeType } from '../../types/focus';

  interface Props {
    nodes: KgNode[];
    edges: KgEdge[];
    activities: EngineActivity[];
    selectedNodeId: string | null;
    onSelectNode: (id: string | null) => void;
    highlightedNodeIds?: Set<string>;
    highlightedInquiryIds?: Set<string>;
  }

  let { nodes, edges, activities, selectedNodeId, onSelectNode, highlightedNodeIds, highlightedInquiryIds }: Props =
    $props();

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

  // Compute tick marks for the time axis
  let ticks = $derived.by(() => {
    if (nodes.length === 0) return [];
    const { min, max, span } = timeRange;
    const result: { position: number; label: string }[] = [];

    const ONE_HOUR = 3600_000;
    const ONE_DAY = 86_400_000;

    let interval: number;
    let formatTick: (d: Date) => string;

    if (span <= ONE_DAY) {
      interval = ONE_HOUR;
      formatTick = (d: Date) => d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    } else {
      interval = ONE_DAY;
      formatTick = (d: Date) => d.toLocaleDateString([], { month: 'short', day: 'numeric' });
    }

    const start = Math.floor(min / interval) * interval;
    for (let t = start; t <= max + interval; t += interval) {
      const position = (t - min) / span;
      if (position >= 0 && position <= 1) {
        result.push({ position, label: formatTick(new Date(t)) });
      }
    }
    return result;
  });

  // Group nodes by type for row rendering
  let nodesByRow = $derived.by(() => {
    const map = new Map<KgNodeType, KgNode[]>();
    for (const type of ROW_ORDER) {
      map.set(type, []);
    }
    for (const node of nodes) {
      const list = map.get(node.node_type);
      if (list) list.push(node);
    }
    return map;
  });

  // Tooltip state
  let tooltipNode = $state<KgNode | null>(null);
  let tooltipActivity = $state<EngineActivity | null>(null);
  let tooltipX = $state(0);
  let tooltipY = $state(0);

  function showNodeTooltip(event: MouseEvent, node: KgNode) {
    tooltipNode = node;
    tooltipActivity = null;
    tooltipX = event.clientX;
    tooltipY = event.clientY;
  }

  function showActivityTooltip(event: MouseEvent, activity: EngineActivity) {
    tooltipActivity = activity;
    tooltipNode = null;
    tooltipX = event.clientX;
    tooltipY = event.clientY;
  }

  function hideTooltip() {
    tooltipNode = null;
    tooltipActivity = null;
  }

  // Timeline content width
  let timelineWidth = $derived(Math.max(MIN_TIMELINE_WIDTH, nodes.length * 20));

  // Whether to show activity row
  let hasActivities = $derived(activities.length > 0);

  // Compute dot opacity for a given node factoring in highlight state
  function dotOpacity(node: KgNode): number {
    const base = Math.max(0.3, node.confidence_score);
    const inquiryFilterActive = highlightedInquiryIds && highlightedInquiryIds.size > 0;
    if (inquiryFilterActive) {
      return node.provenance_id != null && highlightedInquiryIds!.has(node.provenance_id) ? base : 0.1;
    }
    const nodeHighlightActive = highlightedNodeIds && highlightedNodeIds.size > 0;
    if (nodeHighlightActive) {
      return highlightedNodeIds!.has(node.id) ? base : 0.1;
    }
    return base;
  }

  // Whether a node dot should show an accent ring (selected or inquiry-highlighted)
  function dotRing(node: KgNode, isSelected: boolean): string {
    const inquiryFilterActive = highlightedInquiryIds && highlightedInquiryIds.size > 0;
    const inquiryMatch = inquiryFilterActive && node.provenance_id != null && highlightedInquiryIds!.has(node.provenance_id);
    if (isSelected || inquiryMatch) return 'box-shadow: 0 0 0 3px var(--accent-primary);';
    return '';
  }
</script>

<div class="ftv">
  {#if nodes.length === 0}
    <div class="ftv-empty">
      <p class="ftv-empty-title">No timeline data yet</p>
      <p class="ftv-empty-hint">Knowledge graph nodes will appear here as they are created.</p>
    </div>
  {:else}
    <div class="ftv-container">
      <!-- Row labels (sticky left column) -->
      <div class="ftv-labels">
        <div class="ftv-label-header"></div>
        {#each ROW_ORDER as rowType}
          <div class="ftv-label" style="height: {ROW_HEIGHT}px;">
            <span class="ftv-label-dot" style="background: {NODE_COLORS[rowType]};"></span>
            {rowType}
          </div>
        {/each}
        {#if hasActivities}
          <div class="ftv-label ftv-label--activity" style="height: {ACTIVITY_ROW_HEIGHT}px;">
            engine
          </div>
        {/if}
      </div>

      <!-- Scrollable timeline area -->
      <div class="ftv-scroll">
        <div class="ftv-timeline" style="width: {timelineWidth}px;">
          <!-- Time axis header -->
          <div class="ftv-axis">
            {#each ticks as tick}
              <div class="ftv-tick" style="left: {tick.position * 100}%;">
                <div class="ftv-tick-line"></div>
                <span class="ftv-tick-label">{tick.label}</span>
              </div>
            {/each}
          </div>

          <!-- Node rows -->
          {#each ROW_ORDER as rowType}
            <div class="ftv-row" style="height: {ROW_HEIGHT}px;">
              {#each ticks as tick}
                <div class="ftv-gridline" style="left: {tick.position * 100}%;"></div>
              {/each}
              {#each nodesByRow.get(rowType) ?? [] as node}
                {@const size = 8 + 2 * edgeCount(node.id)}
                {@const isSelected = node.id === selectedNodeId}
                <button
                  class="ftv-dot"
                  class:ftv-dot--selected={isSelected}
                  style="
                    left: {timePosition(node.created_at) * 100}%;
                    width: {size}px;
                    height: {size}px;
                    background: {NODE_COLORS[node.node_type]};
                    opacity: {dotOpacity(node)};
                    {dotRing(node, isSelected)}
                  "
                  onclick={() => handleNodeClick(node.id)}
                  onmouseenter={(e) => showNodeTooltip(e, node)}
                  onmouseleave={hideTooltip}
                  aria-label={node.display_name || node.label}
                ></button>
              {/each}
            </div>
          {/each}

          <!-- Activity row -->
          {#if hasActivities}
            <div class="ftv-row ftv-row--activity" style="height: {ACTIVITY_ROW_HEIGHT}px;">
              {#each ticks as tick}
                <div class="ftv-gridline" style="left: {tick.position * 100}%;"></div>
              {/each}
              {#each activities as activity}
                {@const actColor = activity.activity_type === 'synthesis' ? 'var(--accent-warning)' : 'var(--accent-primary)'}
                <button
                  class="ftv-diamond"
                  style="
                    left: {timePosition(activity.created_at) * 100}%;
                    --diamond-color: {actColor};
                  "
                  onmouseenter={(e) => showActivityTooltip(e, activity)}
                  onmouseleave={hideTooltip}
                  aria-label={activity.description}
                ></button>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    </div>
  {/if}

  <!-- Tooltip -->
  {#if tooltipNode}
    <div class="ftv-tooltip" style="left: {tooltipX + 12}px; top: {tooltipY - 8}px;">
      <p class="ftv-tooltip-label">{tooltipNode.display_name || tooltipNode.label}</p>
      <p class="ftv-tooltip-meta">Confidence: {Math.round(tooltipNode.confidence_score * 100)}%</p>
      <p class="ftv-tooltip-meta">Created: {new Date(tooltipNode.created_at).toLocaleString()}</p>
      <p class="ftv-tooltip-meta">Provenance: {tooltipNode.provenance_type}</p>
    </div>
  {/if}
  {#if tooltipActivity}
    <div class="ftv-tooltip" style="left: {tooltipX + 12}px; top: {tooltipY - 8}px;">
      <p class="ftv-tooltip-label">{tooltipActivity.activity_type.replace('_', ' ')}</p>
      <p class="ftv-tooltip-desc">{tooltipActivity.description}</p>
    </div>
  {/if}
</div>

<style>
  .ftv {
    width: 100%;
    height: 100%;
    position: relative;
  }

  .ftv-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    padding: 32px;
    text-align: center;
  }

  .ftv-empty-title {
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-secondary);
    margin: 0 0 6px;
  }

  .ftv-empty-hint {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }

  /* ── Layout ── */
  .ftv-container {
    display: grid;
    grid-template-columns: 100px 1fr;
    height: 100%;
  }

  /* ── Left labels ── */
  .ftv-labels {
    position: sticky;
    left: 0;
    z-index: 2;
    background: var(--bg-primary);
    border-right: 1px solid var(--glass-border);
  }

  .ftv-label-header {
    height: 28px;
    border-bottom: 1px solid var(--glass-border);
  }

  .ftv-label {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: capitalize;
    color: var(--text-secondary);
    border-bottom: 1px solid var(--glass-border);
  }

  .ftv-label--activity {
    font-style: italic;
    color: var(--text-muted);
  }

  .ftv-label-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  /* ── Scrollable timeline ── */
  .ftv-scroll {
    overflow-x: auto;
    overflow-y: hidden;
  }

  .ftv-timeline {
    min-width: 100%;
    position: relative;
  }

  /* ── Time axis ── */
  .ftv-axis {
    position: relative;
    height: 28px;
    border-bottom: 1px solid var(--glass-border);
  }

  .ftv-tick {
    position: absolute;
    top: 0;
    height: 100%;
    transform: translateX(-50%);
  }

  .ftv-tick-line {
    width: 1px;
    height: 8px;
    background: var(--text-muted);
    margin: 0 auto;
  }

  .ftv-tick-label {
    display: block;
    font-size: 0.62rem;
    color: var(--text-muted);
    white-space: nowrap;
    text-align: center;
    margin-top: 2px;
  }

  /* ── Node rows ── */
  .ftv-row {
    position: relative;
    border-bottom: 1px solid var(--glass-border);
  }

  .ftv-row--activity {
    background: var(--bg-secondary);
  }

  .ftv-gridline {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 1px;
    background: var(--glass-border);
    opacity: 0.4;
    pointer-events: none;
  }

  /* ── Node dots ── */
  .ftv-dot {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%);
    border-radius: 50%;
    border: 1.5px solid var(--bg-primary);
    cursor: pointer;
    padding: 0;
    transition: box-shadow 0.15s;
    z-index: 1;
  }

  .ftv-dot:hover {
    filter: brightness(1.2);
  }

  .ftv-dot--selected {
    z-index: 2;
  }

  /* ── Activity diamonds ── */
  .ftv-diamond {
    position: absolute;
    top: 50%;
    transform: translate(-50%, -50%) rotate(45deg);
    width: 10px;
    height: 10px;
    background: var(--diamond-color, var(--accent-primary));
    border: none;
    cursor: pointer;
    padding: 0;
    z-index: 1;
  }

  .ftv-diamond:hover {
    filter: brightness(1.2);
  }

  /* ── Tooltip ── */
  .ftv-tooltip {
    position: fixed;
    z-index: 100;
    padding: 8px 12px;
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
    pointer-events: none;
    max-width: 260px;
  }

  .ftv-tooltip-label {
    font-size: 0.82rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 4px;
  }

  .ftv-tooltip-meta {
    font-size: 0.72rem;
    color: var(--text-muted);
    margin: 0;
    line-height: 1.5;
  }

  .ftv-tooltip-desc {
    font-size: 0.72rem;
    color: var(--text-secondary);
    margin: 2px 0 0;
    line-height: 1.4;
  }

  /* ── Responsive ── */
  @media (max-width: 768px) {
    .ftv-container {
      grid-template-columns: 72px 1fr;
    }

    .ftv-label {
      font-size: 0.65rem;
      padding: 0 6px;
    }

    .ftv-label-dot {
      display: none;
    }
  }
</style>
