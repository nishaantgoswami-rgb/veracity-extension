<script lang="ts">
  // ── Types (mirrored from ProvenanceExplorer) ─────────────────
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

  interface ConvergencePoint {
    node_id: string;
    incoming_paths: number;
    significance: string;
  }

  interface ProvenanceDAG {
    claim_id: string;
    claim_text: string;
    nodes: ProvenanceNode[];
    edges: Array<{ source_id: string; target_id: string; relationship: string; excerpt: string; confidence: number }>;
    root_nodes: string[];
    convergence_points: ConvergencePoint[];
    dead_ends: string[];
    max_depth: number;
  }

  type InsightKind = 'good' | 'warning' | 'problem' | 'neutral';

  interface Insight {
    kind: InsightKind;
    text: string;
    nodeId?: string;
  }

  interface Props {
    dag: ProvenanceDAG | null;
    onInsightClick?: (nodeId: string) => void;
  }

  // ── Props ────────────────────────────────────────────────────
  let { dag, onInsightClick }: Props = $props();

  // ── Helpers ──────────────────────────────────────────────────
  function formatDomain(url: string): string {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; }
  }

  function truncate(s: string, max: number): string {
    return s.length > max ? s.slice(0, max - 1) + '…' : s;
  }

  // ── Derived insights ─────────────────────────────────────────
  let insights = $derived.by<Insight[]>(() => {
    if (!dag) return [];

    const result: Insight[] = [];
    const nodeMap = new Map<string, ProvenanceNode>(dag.nodes.map(n => [n.id, n]));

    // 1. High-significance convergence points
    for (const cp of dag.convergence_points) {
      if (cp.significance === 'HIGH') {
        const n = nodeMap.get(cp.node_id);
        const label = n ? truncate(n.title, 32) : cp.node_id;
        result.push({
          kind: 'warning',
          text: `${cp.incoming_paths} articles trace back to "${label}"`,
          nodeId: cp.node_id,
        });
      }
    }

    // 2. Dead ends
    if (dag.dead_ends.length > 0) {
      result.push({
        kind: 'problem',
        text: `${dag.dead_ends.length} source${dag.dead_ends.length !== 1 ? 's' : ''} ${dag.dead_ends.length !== 1 ? 'are' : 'is a'} dead end${dag.dead_ends.length !== 1 ? 's' : ''} — no further citations found`,
      });
    }

    // 3. Primary sources reached
    const primaryRoots = dag.root_nodes
      .map(id => nodeMap.get(id))
      .filter((n): n is ProvenanceNode => !!n && n.is_primary);

    for (const root of primaryRoots) {
      result.push({
        kind: 'good',
        text: `Reached primary source: ${truncate(root.title, 28)} (${formatDomain(root.url)})`,
        nodeId: root.id,
      });
    }

    // 4. No primary source among roots
    if (primaryRoots.length === 0 && dag.root_nodes.length > 0) {
      result.push({ kind: 'problem', text: 'This claim has no traceable primary source' });
    }

    // 5. Max depth
    if (dag.max_depth > 0) {
      result.push({ kind: 'neutral', text: `Traced ${dag.max_depth} hop${dag.max_depth !== 1 ? 's' : ''} deep` });
    }

    return result;
  });

  const KIND_COLORS: Record<InsightKind, string> = {
    good:    'var(--provenance-high, #3fb950)',
    warning: 'var(--accent-warning, #e3b15b)',
    problem: 'var(--accent-danger, #e06d5f)',
    neutral: 'var(--text-muted, #666)',
  };
</script>

{#if insights.length > 0}
  <div class="pi" role="status" aria-label="Provenance insights">
    <div class="pi-scroll">
      {#each insights as insight}
        {@const color = KIND_COLORS[insight.kind]}
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="pi-chip"
          class:pi-chip--clickable={!!insight.nodeId}
          onclick={() => insight.nodeId && onInsightClick?.(insight.nodeId)}
          title={insight.text}
        >
          <span class="pi-dot" style="background: {color}"></span>
          <span class="pi-text">{insight.text}</span>
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .pi {
    width: 100%;
    overflow: hidden;
    padding: 6px 0;
  }

  .pi-scroll {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding: 2px 12px 6px;
    scrollbar-width: none;
  }

  .pi-scroll::-webkit-scrollbar { display: none; }

  .pi-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    background: var(--glass-bg, rgba(14,14,14,0.78));
    border: 1px solid var(--glass-border, rgba(255,255,255,0.1));
    border-radius: 20px;
    white-space: nowrap;
    flex-shrink: 0;
    transition: background 0.15s, border-color 0.15s;
  }

  .pi-chip--clickable {
    cursor: pointer;
  }

  .pi-chip--clickable:hover {
    background: var(--bg-elevated, #1e1e1e);
    border-color: var(--glass-border-hover, rgba(255,255,255,0.18));
  }

  .pi-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .pi-text {
    font-size: 0.72rem;
    color: var(--text-secondary, #b4b4b4);
    line-height: 1;
  }
</style>
