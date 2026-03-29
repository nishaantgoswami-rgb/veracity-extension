<script lang="ts">
  import type { KgNode, KgEdge } from '../../types/focus';

  interface Props {
    nodes: KgNode[];
    edges: KgEdge[];
    selectedNodeId: string | null;
    onSelectNode: (id: string | null) => void;
    linkedInquiries: { id: string; title: string }[];
    highlightedNodeIds?: Set<string>;
    highlightedInquiryIds?: Set<string>;
  }

  let { nodes, edges, selectedNodeId, onSelectNode, linkedInquiries, highlightedNodeIds, highlightedInquiryIds }: Props =
    $props();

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
    // Cap at 20 concept nodes per What NOT to Do requirement
    const capped = conceptNodes.slice(0, 20);
    return capped.map(cn => {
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

  function isCellSelected(cellNodes: KgNode[]): boolean {
    return cellNodes.some(n => n.id === selectedNodeId);
  }

  function isRowDimmed(inquiryId: string): boolean {
    // Inquiry filter takes priority
    if (highlightedInquiryIds && highlightedInquiryIds.size > 0) {
      return !highlightedInquiryIds.has(inquiryId);
    }
    // Node highlight: dim inquiry rows that have no highlighted nodes
    if (highlightedNodeIds && highlightedNodeIds.size > 0) {
      const rowHasHighlight = nodes.some(
        n => n.provenance_id === inquiryId && highlightedNodeIds!.has(n.id)
      );
      return !rowHasHighlight;
    }
    return false;
  }
</script>

<div class="mv">
  {#if linkedInquiries.length === 0 || themes.length === 0}
    <div class="mv-empty">
      <p class="mv-empty-text">No matrix data yet</p>
    </div>
  {:else}
    <div class="mv-header">
      <button class="mv-sort-btn" onclick={toggleSort}>
        Sort: {sortMode === 'alpha' ? 'A–Z' : 'Most Populated'}
      </button>
    </div>
    <div class="mv-scroll">
      <table class="mv-table">
        <thead>
          <tr>
            <th class="mv-corner-cell"></th>
            {#each sortedThemes as theme}
              <th class="mv-header-cell">{theme.label}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each linkedInquiries as inquiry}
            <tr class:mv-row-dimmed={isRowDimmed(inquiry.id)}>
              <th class="mv-row-header">{inquiry.title}</th>
              {#each sortedThemes as theme}
                {@const cellNodes = getCellNodes(inquiry.id, theme)}
                {@const avg = cellConfidence(cellNodes)}
                {@const cls = avg > 0 ? confidenceClass(avg) : ''}
                {@const selected = isCellSelected(cellNodes)}
                <td
                  class="mv-cell {cls} {avg === 0 ? 'gap' : ''} {selected ? 'selected' : ''}"
                  onclick={() => handleCellClick(cellNodes)}
                  role={avg > 0 ? 'button' : undefined}
                  tabindex={avg > 0 ? 0 : undefined}
                  onkeydown={(e) => e.key === 'Enter' && handleCellClick(cellNodes)}
                >
                  {#if avg > 0}
                    <span class="mv-cell-value">{Math.round(avg * 100)}%</span>
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</div>

<style>
  .mv {
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
  }

  .mv-empty {
    padding: 32px;
    text-align: center;
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .mv-empty-text {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }

  .mv-header {
    display: flex;
    justify-content: flex-end;
    padding: 8px 12px;
    border-bottom: 1px solid var(--glass-border);
  }

  .mv-sort-btn {
    padding: 4px 10px;
    border: 1px solid var(--glass-border);
    border-radius: 4px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.15s;
  }

  .mv-sort-btn:hover {
    border-color: var(--glass-border-hover);
    color: var(--text-primary);
  }

  .mv-scroll {
    overflow-x: auto;
    flex: 1;
    padding: 12px;
  }

  .mv-table {
    border-collapse: collapse;
    min-width: 100%;
  }

  .mv-corner-cell {
    position: sticky;
    left: 0;
    z-index: 2;
    background: var(--bg-secondary);
    min-width: 150px;
    max-width: 200px;
  }

  .mv-header-cell {
    padding: 8px 12px;
    text-align: center;
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--text-secondary);
    background: var(--bg-secondary);
    border-bottom: 1px solid var(--glass-border);
    white-space: nowrap;
    min-width: 60px;
    max-width: 120px;
  }

  .mv-row-header {
    position: sticky;
    left: 0;
    z-index: 1;
    padding: 8px 12px;
    text-align: left;
    font-size: 0.8rem;
    font-weight: 500;
    color: var(--text-primary);
    background: var(--bg-secondary);
    border-right: 1px solid var(--glass-border);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 200px;
    min-width: 150px;
  }

  .mv-row-dimmed {
    opacity: 0.15;
    pointer-events: none;
  }

  .mv-cell {
    padding: 10px;
    text-align: center;
    min-width: 60px;
    max-width: 120px;
    min-height: 40px;
    max-height: 60px;
    border: 1px solid var(--glass-border);
    background: var(--bg-secondary);
    transition: all 0.15s;
  }

  .mv-cell.gap {
    background: color-mix(in srgb, var(--text-muted) 5%, transparent);
    border-style: dashed;
    opacity: 0.6;
  }

  .mv-cell.high {
    background: color-mix(in srgb, var(--accent-success) 20%, transparent);
  }

  .mv-cell.medium {
    background: color-mix(in srgb, var(--accent-warning) 20%, transparent);
  }

  .mv-cell.low {
    background: color-mix(in srgb, var(--accent-danger) 20%, transparent);
  }

  .mv-cell.selected {
    outline: 3px solid var(--accent-primary);
    outline-offset: -1px;
  }

  .mv-cell:not(.gap) {
    cursor: pointer;
  }

  .mv-cell:not(.gap):hover {
    border-color: var(--glass-border-hover);
  }

  .mv-cell-value {
    font-size: 0.75rem;
    font-weight: 500;
    color: var(--text-primary);
  }

  /* Responsive: on screens < 768px, keep row headers visible */
  @media (max-width: 767px) {
    .mv-scroll {
      position: relative;
    }

    .mv-row-header {
      position: sticky;
      left: 0;
      z-index: 3;
    }

    .mv-corner-cell {
      position: sticky;
      left: 0;
      z-index: 4;
    }
  }
</style>
