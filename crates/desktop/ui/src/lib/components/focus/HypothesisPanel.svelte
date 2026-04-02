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

  // Drag-over tracking
  let dragOverId: string | null = $state(null);

  // Counts per status
  let counts = $derived({
    all: hypotheses.length,
    active: hypotheses.filter(h => h.status === 'active').length,
    confirmed: hypotheses.filter(h => h.status === 'confirmed').length,
    refuted: hypotheses.filter(h => h.status === 'refuted').length,
    abandoned: hypotheses.filter(h => h.status === 'abandoned').length,
  });

  // Filtered hypotheses
  let filteredHypotheses = $derived(
    activeFilter === 'all'
      ? hypotheses
      : hypotheses.filter(h => h.status === activeFilter)
  );

  const filters: Array<{ key: HypothesisStatus | 'all'; label: string }> = [
    { key: 'all', label: 'All' },
    { key: 'active', label: 'Active' },
    { key: 'confirmed', label: 'Confirmed' },
    { key: 'refuted', label: 'Refuted' },
    { key: 'abandoned', label: 'Abandoned' },
  ];

  // Node lookup map
  let nodeMap = $derived(
    new Map(nodes.map(n => [n.id, n]))
  );

  // ACH matrix data
  let matrixEvidenceNodes = $derived.by(() => {
    // Collect all evidence node IDs across hypotheses with their link count
    const nodeCounts = new Map<string, number>();
    for (const h of hypotheses) {
      for (const ev of h.evidence) {
        nodeCounts.set(ev.node_id, (nodeCounts.get(ev.node_id) || 0) + 1);
      }
    }
    // Sort by count descending, take top 10
    return [...nodeCounts.entries()]
      .sort((a, b) => b[1] - a[1])
      .slice(0, 10)
      .map(([id]) => nodeMap.get(id))
      .filter((n): n is KgNode => n !== undefined);
  });

  let showMatrix = $derived(
    hypotheses.length >= 2 && matrixEvidenceNodes.length >= 2
  );

  function toggleExpand(id: string) {
    const next = new Set(expandedIds);
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    expandedIds = next;
  }

  function getEvidenceSummary(evidence: Hypothesis['evidence']): { supporting: number; contradicting: number; neutral: number } {
    let supporting = 0, contradicting = 0, neutral = 0;
    for (const ev of evidence) {
      if (ev.relation === 'supports') supporting++;
      else if (ev.relation === 'contradicts') contradicting++;
      else neutral++;
    }
    return { supporting, contradicting, neutral };
  }

  function getGroupedEvidence(evidence: Hypothesis['evidence']): Record<EvidenceRelation, Array<{ ev: Hypothesis['evidence'][0]; node: KgNode | undefined }>> {
    const groups: Record<EvidenceRelation, Array<{ ev: Hypothesis['evidence'][0]; node: KgNode | undefined }>> = {
      supports: [],
      contradicts: [],
      neutral: [],
    };
    for (const ev of evidence) {
      groups[ev.relation].push({ ev, node: nodeMap.get(ev.node_id) });
    }
    return groups;
  }

  function handleSubmit() {
    const trimmed = newStatement.trim();
    if (trimmed) {
      onCreateHypothesis(trimmed);
      newStatement = '';
    }
  }

  function handleDragOver(e: DragEvent, hypothesisId: string) {
    if (e.dataTransfer?.types.includes('application/x-kg-node-id')) {
      e.preventDefault();
      dragOverId = hypothesisId;
    }
  }

  function handleDragLeave(hypothesisId: string) {
    if (dragOverId === hypothesisId) {
      dragOverId = null;
    }
  }

  function handleDrop(e: DragEvent, hypothesis: Hypothesis) {
    e.preventDefault();
    dragOverId = null;
    const nodeId = e.dataTransfer?.getData('application/x-kg-node-id');
    if (!nodeId) return;

    // Don't add duplicate evidence
    if (hypothesis.evidence.some(ev => ev.node_id === nodeId)) return;

    // Determine relation by checking edges to existing evidence nodes
    const relation = inferRelation(nodeId, hypothesis);

    const newEvidence = {
      node_id: nodeId,
      relation,
      linked_at: new Date().toISOString(),
    };

    onUpdateHypothesis(hypothesis.id, {
      evidence: [...hypothesis.evidence, newEvidence],
    });
  }

  function inferRelation(nodeId: string, hypothesis: Hypothesis): EvidenceRelation {
    // Check if the dropped node has edges connecting to existing evidence nodes
    const existingNodeIds = new Set(hypothesis.evidence.map(ev => ev.node_id));
    const existingRelations = new Map(hypothesis.evidence.map(ev => [ev.node_id, ev.relation]));

    for (const edge of edges) {
      const connectedId =
        edge.from_node_id === nodeId ? edge.to_node_id :
        edge.to_node_id === nodeId ? edge.from_node_id :
        null;

      if (connectedId && existingNodeIds.has(connectedId)) {
        const existingRelation = existingRelations.get(connectedId);
        if (existingRelation === 'supports') return 'supports';
        if (existingRelation === 'contradicts') return 'contradicts';
      }
    }

    return 'neutral';
  }

  function getRelationForMatrix(hypothesis: Hypothesis, nodeId: string): EvidenceRelation | null {
    const ev = hypothesis.evidence.find(e => e.node_id === nodeId);
    return ev ? ev.relation : null;
  }

  function truncate(text: string, maxLen: number): string {
    return text.length > maxLen ? text.slice(0, maxLen) + '...' : text;
  }
</script>

<div class="hp">
  {#if hypotheses.length === 0}
    <div class="hp-empty">
      <p class="hp-empty-text">No hypotheses created yet. Add one below to start your analysis.</p>
    </div>
  {:else}
    <!-- Filter bar -->
    <div class="hp-filters">
      {#each filters as filter}
        <button
          class="hp-filter-pill"
          class:active={activeFilter === filter.key}
          class:f-active={filter.key === 'active'}
          class:f-confirmed={filter.key === 'confirmed'}
          class:f-refuted={filter.key === 'refuted'}
          class:f-abandoned={filter.key === 'abandoned'}
          onclick={() => activeFilter = filter.key}
        >
          {filter.label}
          <span class="hp-filter-count">{counts[filter.key]}</span>
        </button>
      {/each}
    </div>

    <!-- Hypothesis cards -->
    <div class="hp-list">
      {#each filteredHypotheses as hypothesis (hypothesis.id)}
        {@const expanded = expandedIds.has(hypothesis.id)}
        {@const summary = getEvidenceSummary(hypothesis.evidence)}
        {@const isSelected = selectedHypothesisId === hypothesis.id}
        {@const isDragOver = dragOverId === hypothesis.id}
        <div
          class="hp-card"
          class:active={hypothesis.status === 'active'}
          class:confirmed={hypothesis.status === 'confirmed'}
          class:refuted={hypothesis.status === 'refuted'}
          class:abandoned={hypothesis.status === 'abandoned'}
          class:selected={isSelected}
          class:drag-over={isDragOver}
          role="button"
          tabindex="0"
          onclick={() => onSelectHypothesis(isSelected ? null : hypothesis.id)}
          onkeydown={(e: KeyboardEvent) => {
            if (e.key === 'Enter' || e.key === ' ') {
              e.preventDefault();
              onSelectHypothesis(isSelected ? null : hypothesis.id);
            }
          }}
          ondragover={(e: DragEvent) => handleDragOver(e, hypothesis.id)}
          ondragleave={() => handleDragLeave(hypothesis.id)}
          ondrop={(e: DragEvent) => handleDrop(e, hypothesis)}
        >
          <div class="hp-card-header">
            <div class="hp-card-left">
              <span class="hp-status-badge">{hypothesis.status}</span>
              <span class="hp-confidence-label">{Math.round(hypothesis.confidence * 100)}%</span>
            </div>
            {#if hypothesis.evidence.length > 0}
              <button
                class="hp-expand-btn"
                class:open={expanded}
                onclick={(e: MouseEvent) => { e.stopPropagation(); toggleExpand(hypothesis.id); }}
                aria-label={expanded ? 'Collapse evidence' : 'Expand evidence'}
              >
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                  <polyline points="6 9 12 15 18 9"/>
                </svg>
              </button>
            {/if}
          </div>

          <p class="hp-statement">{hypothesis.statement}</p>

          <!-- Confidence bar -->
          <div class="hp-confidence-bar">
            <div
              class="hp-confidence-fill"
              style="width: {Math.round(hypothesis.confidence * 100)}%"
            ></div>
          </div>

          <!-- Evidence summary -->
          <p class="hp-evidence-summary">
            {summary.supporting} supporting, {summary.contradicting} contradicting, {summary.neutral} neutral
          </p>

          <!-- Expanded evidence section -->
          {#if expanded && hypothesis.evidence.length > 0}
            {@const grouped = getGroupedEvidence(hypothesis.evidence)}
            <div class="hp-evidence-chain">
              {#each (['supports', 'contradicts', 'neutral'] as const) as relation}
                {#if grouped[relation].length > 0}
                  <span class="hp-evidence-heading">{relation}</span>
                  {#each grouped[relation] as { ev, node }}
                    <div
                      class="hp-evidence-item"
                      class:supports={relation === 'supports'}
                      class:contradicts={relation === 'contradicts'}
                      class:neutral={relation === 'neutral'}
                    >
                      <div class="hp-evidence-top">
                        {#if node}
                          <span class="hp-node-type-badge">{node.node_type}</span>
                          <span class="hp-evidence-label">{node.display_name || node.label}</span>
                          <span class="hp-evidence-score">{Math.round(node.confidence_score * 100)}%</span>
                        {:else}
                          <span class="hp-evidence-label hp-evidence-missing">Unknown node ({ev.node_id})</span>
                        {/if}
                      </div>
                    </div>
                  {/each}
                {/if}
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  <!-- Add hypothesis form -->
  <div class="hp-add-form">
    <input
      class="hp-add-input"
      type="text"
      placeholder="Enter a hypothesis statement..."
      bind:value={newStatement}
      onkeydown={(e: KeyboardEvent) => { if (e.key === 'Enter') handleSubmit(); }}
    />
    <button
      class="hp-add-btn"
      onclick={handleSubmit}
      disabled={!newStatement.trim()}
    >
      Add Hypothesis
    </button>
  </div>

  <!-- ACH Mini-Matrix -->
  {#if showMatrix}
    <div class="hp-matrix-section">
      <span class="hp-matrix-heading">ACH Matrix</span>
      <div class="hp-matrix-scroll">
        <table class="hp-matrix">
          <thead>
            <tr>
              <th class="hp-matrix-corner"></th>
              {#each hypotheses as h}
                <th class="hp-matrix-col-header" title={h.statement}>
                  {truncate(h.statement, 30)}
                </th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each matrixEvidenceNodes as node}
              <tr>
                <td class="hp-matrix-row-header" title={node.display_name || node.label}>
                  {truncate(node.display_name || node.label, 30)}
                </td>
                {#each hypotheses as h}
                  {@const rel = getRelationForMatrix(h, node.id)}
                  <td class="hp-matrix-cell" class:supports={rel === 'supports'} class:contradicts={rel === 'contradicts'} class:neutral={rel === 'neutral'}>
                    {#if rel === 'supports'}
                      <span class="hp-matrix-mark supports">+</span>
                    {:else if rel === 'contradicts'}
                      <span class="hp-matrix-mark contradicts">-</span>
                    {:else if rel === 'neutral'}
                      <span class="hp-matrix-mark neutral">?</span>
                    {/if}
                  </td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <div class="hp-matrix-legend">
        <span class="hp-matrix-legend-item"><span class="hp-matrix-mark supports">+</span> supports</span>
        <span class="hp-matrix-legend-item"><span class="hp-matrix-mark contradicts">-</span> contradicts</span>
        <span class="hp-matrix-legend-item"><span class="hp-matrix-mark neutral">?</span> neutral</span>
      </div>
    </div>
  {/if}
</div>

<style>
  .hp {
    max-width: 100%;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .hp-empty {
    padding: 32px;
    text-align: center;
  }

  .hp-empty-text {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }

  /* -- Filter bar -- */
  .hp-filters {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .hp-filter-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 20px;
    background: transparent;
    color: var(--text-tertiary);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.15s;
  }

  .hp-filter-pill:hover {
    border-color: var(--glass-border-hover);
    color: var(--text-secondary);
  }

  .hp-filter-pill.active {
    background: var(--glass-border-glow);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .hp-filter-pill.active.f-active {
    background: var(--glass-border-glow);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .hp-filter-pill.active.f-confirmed {
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
    border-color: var(--accent-success);
    color: var(--accent-success);
  }

  .hp-filter-pill.active.f-refuted {
    background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
    border-color: var(--accent-danger);
    color: var(--accent-danger);
  }

  .hp-filter-pill.active.f-abandoned {
    background: color-mix(in srgb, var(--text-muted) 12%, transparent);
    border-color: var(--text-muted);
    color: var(--text-muted);
  }

  .hp-filter-count {
    font-size: 0.65rem;
    font-weight: 700;
    min-width: 18px;
    height: 18px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 9px;
    background: var(--glass-border);
  }

  .hp-filter-pill.active .hp-filter-count {
    background: var(--glass-border-glow);
  }

  /* -- Hypothesis cards -- */
  .hp-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(380px, 1fr));
    gap: 10px;
  }

  .hp-card {
    padding: 12px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-secondary);
    transition: border-color 0.15s;
    cursor: pointer;
  }

  .hp-card:hover {
    border-color: var(--glass-border-hover);
  }

  .hp-card.selected {
    border-color: var(--accent-primary);
  }

  .hp-card.drag-over {
    outline: 2px dashed var(--accent-primary);
    outline-offset: -2px;
  }

  .hp-card.active {
    border-left: 3px solid var(--accent-primary);
  }

  .hp-card.confirmed {
    border-left: 3px solid var(--accent-success);
  }

  .hp-card.refuted {
    border-left: 3px solid var(--accent-danger);
  }

  .hp-card.abandoned {
    border-left: 3px solid var(--text-muted);
  }

  .hp-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }

  .hp-card-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .hp-status-badge {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 3px 8px;
    border-radius: 4px;
  }

  .hp-card.active .hp-status-badge {
    background: var(--glass-border-hover);
    color: var(--accent-primary);
  }

  .hp-card.confirmed .hp-status-badge {
    background: color-mix(in srgb, var(--accent-success) 15%, transparent);
    color: var(--accent-success);
  }

  .hp-card.refuted .hp-status-badge {
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
    color: var(--accent-danger);
  }

  .hp-card.abandoned .hp-status-badge {
    background: color-mix(in srgb, var(--text-muted) 15%, transparent);
    color: var(--text-muted);
  }

  .hp-confidence-label {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .hp-expand-btn {
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
  }

  .hp-expand-btn:hover {
    background: var(--bg-hover);
    color: var(--text-secondary);
  }

  .hp-expand-btn.open {
    transform: rotate(180deg);
  }

  .hp-statement {
    font-size: 0.9rem;
    color: var(--text-primary);
    line-height: 1.6;
    margin: 0 0 10px;
  }

  /* -- Confidence bar -- */
  .hp-confidence-bar {
    height: 3px;
    background: var(--bg-tertiary);
    border-radius: 2px;
    overflow: hidden;
    margin-bottom: 8px;
  }

  .hp-confidence-fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.3s ease;
  }

  .hp-card.active .hp-confidence-fill {
    background: var(--accent-primary);
  }

  .hp-card.confirmed .hp-confidence-fill {
    background: var(--accent-success);
  }

  .hp-card.refuted .hp-confidence-fill {
    background: var(--accent-danger);
  }

  .hp-card.abandoned .hp-confidence-fill {
    background: var(--text-muted);
  }

  .hp-evidence-summary {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    margin: 0;
  }

  /* -- Evidence chain (expanded) -- */
  .hp-evidence-chain {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--glass-border);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .hp-evidence-heading {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .hp-evidence-item {
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--bg-tertiary);
  }

  .hp-evidence-item.supports {
    border-left: 3px solid var(--accent-success);
  }

  .hp-evidence-item.contradicts {
    border-left: 3px solid var(--accent-danger);
  }

  .hp-evidence-item.neutral {
    border-left: 3px solid var(--text-muted);
  }

  .hp-evidence-top {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .hp-node-type-badge {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 3px;
    background: var(--glass-border-glow);
    color: var(--accent-primary);
  }

  .hp-evidence-label {
    font-size: 0.8rem;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hp-evidence-missing {
    color: var(--text-muted);
    font-style: italic;
  }

  .hp-evidence-score {
    font-size: 0.7rem;
    color: var(--text-muted);
    margin-left: auto;
    flex-shrink: 0;
  }

  /* -- Add hypothesis form -- */
  .hp-add-form {
    display: flex;
    gap: 8px;
  }

  .hp-add-input {
    flex: 1;
    padding: 8px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-secondary);
    color: var(--text-primary);
    font-size: 0.85rem;
    outline: none;
    transition: border-color 0.15s;
  }

  .hp-add-input:focus {
    border-color: var(--accent-primary);
  }

  .hp-add-input::placeholder {
    color: var(--text-muted);
  }

  .hp-add-btn {
    padding: 8px 16px;
    border: 1px solid var(--accent-primary);
    border-radius: 8px;
    background: var(--glass-border-glow);
    color: var(--accent-primary);
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
    transition: all 0.15s;
    white-space: nowrap;
  }

  .hp-add-btn:hover:not(:disabled) {
    background: var(--glass-border-hover);
  }

  .hp-add-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  /* -- ACH Matrix -- */
  .hp-matrix-section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .hp-matrix-heading {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .hp-matrix-scroll {
    overflow-x: auto;
  }

  .hp-matrix {
    border-collapse: collapse;
    font-size: 0.7rem;
    width: 100%;
  }

  .hp-matrix th,
  .hp-matrix td {
    border: 1px solid var(--glass-border);
    padding: 4px;
    text-align: center;
  }

  .hp-matrix-corner {
    background: var(--bg-secondary);
  }

  .hp-matrix-col-header {
    background: var(--bg-secondary);
    color: var(--text-secondary);
    font-weight: 600;
    max-width: 120px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hp-matrix-row-header {
    background: var(--bg-secondary);
    color: var(--text-secondary);
    font-weight: 500;
    text-align: left;
    max-width: 150px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .hp-matrix-cell {
    width: 40px;
    min-width: 40px;
    background: var(--bg-primary);
  }

  .hp-matrix-mark {
    font-weight: 700;
    font-size: 0.85rem;
  }

  .hp-matrix-mark.supports {
    color: var(--accent-success);
  }

  .hp-matrix-mark.contradicts {
    color: var(--accent-danger);
  }

  .hp-matrix-mark.neutral {
    color: var(--text-muted);
  }

  .hp-matrix-legend {
    display: flex;
    gap: 16px;
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .hp-matrix-legend-item {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }

  /* -- Responsive -- */
  @media (max-width: 768px) {
    .hp-filters {
      gap: 4px;
    }

    .hp-filter-pill {
      padding: 5px 10px;
      font-size: 0.7rem;
    }

    .hp-card {
      padding: 12px;
    }

    .hp-list {
      grid-template-columns: 1fr;
    }

    .hp-add-form {
      flex-direction: column;
    }
  }
</style>
