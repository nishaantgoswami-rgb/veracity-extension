<script lang="ts">
  import type { KgNode, KgEdge, KgNodeType, ConfidenceLevel } from '../../types/focus';

  // Use KgNodeType consistently (alias for backward compat in templates)
  type NodeType = KgNodeType;

  // ── Props ──
  interface Props {
    node: KgNode | null;
    edges: KgEdge[];
    allNodes: KgNode[];
    linkedInquiries: { id: string; title: string }[];
    onNavigateToInquiry: (id: string) => void;
    onNavigateToNode: (id: string) => void;
    onDeleteNode?: (nodeId: string) => void;
    onUpdateNode?: (nodeId: string, updates: { label?: string; display_name?: string | null }) => void;
    onDeleteEdge?: (edgeId: string) => void;
    onAddEdge?: (fromNodeId: string, toNodeId: string, relationshipType: string) => void;
  }

  let {
    node, edges, allNodes, linkedInquiries,
    onNavigateToInquiry, onNavigateToNode,
    onDeleteNode, onUpdateNode, onDeleteEdge, onAddEdge,
  }: Props = $props();

  // ── Inline editing state ──
  let isEditingLabel = $state(false);
  let editLabelValue = $state('');

  // ── Connect-to state ──
  let isConnecting = $state(false);
  let connectRelType = $state('relates');

  // ── Delete confirmation ──
  let confirmDeleteNodeId: string | null = $state(null);
  let confirmDeleteEdgeId: string | null = $state(null);

  const RELATIONSHIP_TYPES = ['supports', 'contradicts', 'relates', 'caused_by', 'part_of', 'references'];

  function startEditLabel() {
    if (!node) return;
    editLabelValue = node.display_name || node.label;
    isEditingLabel = true;
  }

  function saveLabel() {
    if (!node || !onUpdateNode) return;
    const trimmed = editLabelValue.trim();
    if (trimmed && trimmed !== (node.display_name || node.label)) {
      onUpdateNode(node.id, { label: trimmed, display_name: trimmed });
    }
    isEditingLabel = false;
  }

  function handleLabelKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') saveLabel();
    if (e.key === 'Escape') isEditingLabel = false;
  }

  function handleDeleteNode() {
    if (!node || !onDeleteNode) return;
    if (confirmDeleteNodeId === node.id) {
      onDeleteNode(node.id);
      confirmDeleteNodeId = null;
    } else {
      confirmDeleteNodeId = node.id;
    }
  }

  function handleDeleteEdge(edgeId: string) {
    if (!onDeleteEdge) return;
    if (confirmDeleteEdgeId === edgeId) {
      onDeleteEdge(edgeId);
      confirmDeleteEdgeId = null;
    } else {
      confirmDeleteEdgeId = edgeId;
    }
  }

  function handleConnectTo(targetNodeId: string) {
    if (!node || !onAddEdge) return;
    onAddEdge(node.id, targetNodeId, connectRelType);
    isConnecting = false;
  }

  // Reset state when node changes
  $effect(() => {
    void node;
    isEditingLabel = false;
    isConnecting = false;
    confirmDeleteNodeId = null;
    confirmDeleteEdgeId = null;
  });

  // Candidate nodes for "connect to" (exclude self and already-connected)
  let connectCandidates = $derived(() => {
    if (!node) return [];
    const connectedIds = new Set<string>();
    connectedIds.add(node.id);
    for (const edge of edges) {
      if (edge.from_node_id === node.id) connectedIds.add(edge.to_node_id);
      if (edge.to_node_id === node.id) connectedIds.add(edge.from_node_id);
    }
    return allNodes.filter(n => !connectedIds.has(n.id));
  });

  // ── Constants ──
  const NODE_TYPE_LABELS: Record<NodeType, string> = {
    entity: 'Entity',
    concept: 'Concept',
    claim: 'Claim',
    source: 'Source',
    event: 'Event',
  };

  const NODE_TYPE_COLORS: Record<NodeType, string> = {
    entity: '#7AB8E6',
    concept: '#E6C97A',
    claim: '#7AE6A0',
    source: '#E67A7A',
    event: '#C97AE6',
  };

  const CONFIDENCE_LABELS: Record<ConfidenceLevel, string> = {
    low: 'Low',
    medium: 'Medium',
    high: 'High',
    very_high: 'Very High',
  };

  const CONFIDENCE_WIDTHS: Record<ConfidenceLevel, number> = {
    low: 25,
    medium: 50,
    high: 75,
    very_high: 100,
  };

  // ── Derived (summary mode — no node selected) ──
  let totalNodes = $derived(allNodes.length);
  let totalEdges = $derived(edges.length);

  let confidenceDistribution = $derived(() => {
    const dist: Record<ConfidenceLevel, number> = { low: 0, medium: 0, high: 0, very_high: 0 };
    for (const n of allNodes) {
      dist[n.confidence_level]++;
    }
    return dist;
  });

  let nodeTypeDistribution = $derived(() => {
    const dist: Record<string, number> = {};
    for (const n of allNodes) {
      dist[n.node_type] = (dist[n.node_type] || 0) + 1;
    }
    return dist;
  });

  // ── Derived (node selected mode) ──

  // Edges connected to selected node
  let connectedEdges = $derived(
    node ? edges.filter(e => e.from_node_id === node.id || e.to_node_id === node.id) : []
  );

  // 1-hop neighbors
  let relatedNodes = $derived(() => {
    if (!node) return [];
    const neighborIds = new Set<string>();
    for (const edge of connectedEdges) {
      if (edge.from_node_id === node.id) neighborIds.add(edge.to_node_id);
      if (edge.to_node_id === node.id) neighborIds.add(edge.from_node_id);
    }
    return allNodes.filter(n => neighborIds.has(n.id));
  });

  // Get the other node in an edge (relative to selected node)
  function getOtherNode(edge: KgEdge): KgNode | undefined {
    if (!node) return undefined;
    const otherId = edge.from_node_id === node.id ? edge.to_node_id : edge.from_node_id;
    return allNodes.find(n => n.id === otherId);
  }

  // Get direction label for an edge (relative to selected node)
  function getEdgeDirection(edge: KgEdge): string {
    if (!node) return '';
    return edge.from_node_id === node.id ? 'outgoing' : 'incoming';
  }

  // Filter metadata to show only non-empty values
  function displayMetadata(meta: Record<string, unknown>): [string, string][] {
    return Object.entries(meta)
      .filter(([, v]) => v !== null && v !== undefined && v !== '')
      .map(([k, v]) => [k, typeof v === 'object' ? JSON.stringify(v) : String(v)]);
  }
</script>

<div class="ip">
  {#if node}
    <!-- ── Node Selected View ── -->
    <div class="ip-scroll">

      <!-- Header -->
      <div class="ip-header">
        <div class="ip-header-top">
          {#if isEditingLabel}
            <input
              class="ip-name-input"
              bind:value={editLabelValue}
              onblur={saveLabel}
              onkeydown={handleLabelKeydown}
            />
          {:else}
            <button
              type="button"
              class="ip-name"
              class:editable={!!onUpdateNode}
              onclick={onUpdateNode ? startEditLabel : undefined}
              title={onUpdateNode ? 'Click to edit' : ''}
            >{node.display_name || node.label}</button>
          {/if}
          {#if onDeleteNode}
            <button
              class="ip-delete-btn"
              class:confirm={confirmDeleteNodeId === node.id}
              onclick={handleDeleteNode}
              title={confirmDeleteNodeId === node.id ? 'Click again to confirm' : 'Delete node'}
            >
              {#if confirmDeleteNodeId === node.id}
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                  <polyline points="20 6 9 17 4 12"/>
                </svg>
              {:else}
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                  <polyline points="3 6 5 6 21 6"/>
                  <path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>
                </svg>
              {/if}
            </button>
          {/if}
        </div>
        <div class="ip-badges">
          <span
            class="ip-type-badge"
            style="background: {NODE_TYPE_COLORS[node.node_type]}20; color: {NODE_TYPE_COLORS[node.node_type]}"
          >
            {NODE_TYPE_LABELS[node.node_type]}
          </span>
        </div>
        <!-- Confidence meter -->
        <div class="ip-confidence">
          <span class="ip-confidence-label">Confidence: {CONFIDENCE_LABELS[node.confidence_level]}</span>
          <div class="ip-confidence-bar">
            <div
              class="ip-confidence-fill"
              style="width: {CONFIDENCE_WIDTHS[node.confidence_level]}%; background: {NODE_TYPE_COLORS[node.node_type]}"
            ></div>
          </div>
          <span class="ip-confidence-pct">{Math.round(node.confidence_score * 100)}%</span>
        </div>
      </div>

      <!-- Provenance -->
      <section class="ip-section">
        <h4 class="ip-section-title">Provenance</h4>
        {#if linkedInquiries.length > 0}
          <div class="ip-provenance-list">
            {#each linkedInquiries as inquiry}
              <button
                class="ip-provenance-item"
                onclick={() => onNavigateToInquiry(inquiry.id)}
              >
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                  <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>
                </svg>
                <span>{inquiry.title}</span>
              </button>
            {/each}
          </div>
        {:else}
          <p class="ip-empty">No linked inquiries</p>
        {/if}
        <div class="ip-provenance-source">
          <span class="ip-meta-label">Added by:</span>
          <span class="ip-meta-value">{node.provenance_type}</span>
        </div>
      </section>

      <!-- Evidence (connected edges) -->
      <section class="ip-section">
        <h4 class="ip-section-title">Evidence ({connectedEdges.length})</h4>
        {#if connectedEdges.length === 0}
          <p class="ip-empty">No connections</p>
        {:else}
          <div class="ip-evidence-list">
            {#each connectedEdges as edge}
              {@const other = getOtherNode(edge)}
              {@const direction = getEdgeDirection(edge)}
              {#if other}
                <div
                  class="ip-evidence-item"
                  class:supports={edge.relationship_type === 'supports'}
                  class:contradicts={edge.relationship_type === 'contradicts'}
                >
                  <div class="ip-evidence-top">
                    <span class="ip-rel-badge">{edge.relationship_type}</span>
                    <span class="ip-direction-badge">{direction}</span>
                    {#if onDeleteEdge}
                      <button
                        class="ip-edge-delete-btn"
                        class:confirm={confirmDeleteEdgeId === edge.id}
                        onclick={() => handleDeleteEdge(edge.id)}
                        title={confirmDeleteEdgeId === edge.id ? 'Click again to confirm' : 'Delete edge'}
                      >
                        <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round">
                          <line x1="18" y1="6" x2="6" y2="18"/>
                          <line x1="6" y1="6" x2="18" y2="18"/>
                        </svg>
                      </button>
                    {/if}
                  </div>
                  <button
                    class="ip-evidence-node"
                    onclick={() => onNavigateToNode(other.id)}
                  >
                    <span
                      class="ip-node-dot"
                      style="background: {NODE_TYPE_COLORS[other.node_type]}"
                    ></span>
                    {other.display_name || other.label}
                  </button>
                  <div class="ip-evidence-confidence">
                    {Math.round(edge.confidence_score * 100)}% confidence
                  </div>
                </div>
              {/if}
            {/each}
          </div>
        {/if}
      </section>

      <!-- Related Nodes (1-hop neighbors) -->
      <section class="ip-section">
        <h4 class="ip-section-title">Related Nodes ({relatedNodes().length})</h4>
        {#if relatedNodes().length === 0}
          <p class="ip-empty">No related nodes</p>
        {:else}
          <div class="ip-related-list">
            {#each relatedNodes() as related}
              <button
                class="ip-related-item"
                onclick={() => onNavigateToNode(related.id)}
              >
                <span
                  class="ip-node-dot"
                  style="background: {NODE_TYPE_COLORS[related.node_type]}"
                ></span>
                <span class="ip-related-name">{related.display_name || related.label}</span>
                <span class="ip-related-type">{NODE_TYPE_LABELS[related.node_type]}</span>
              </button>
            {/each}
          </div>
        {/if}
      </section>

      <!-- Connect to... -->
      {#if onAddEdge}
        <section class="ip-section">
          {#if isConnecting}
            <h4 class="ip-section-title">Connect to...</h4>
            <div class="ip-connect-controls">
              <select class="ip-connect-select" bind:value={connectRelType}>
                {#each RELATIONSHIP_TYPES as relType}
                  <option value={relType}>{relType}</option>
                {/each}
              </select>
            </div>
            {#if connectCandidates().length === 0}
              <p class="ip-empty">All nodes are already connected</p>
            {:else}
              <div class="ip-connect-list">
                {#each connectCandidates() as candidate}
                  <button
                    class="ip-connect-item"
                    onclick={() => handleConnectTo(candidate.id)}
                  >
                    <span
                      class="ip-node-dot"
                      style="background: {NODE_TYPE_COLORS[candidate.node_type]}"
                    ></span>
                    <span class="ip-connect-name">{candidate.display_name || candidate.label}</span>
                    <span class="ip-connect-type">{NODE_TYPE_LABELS[candidate.node_type]}</span>
                  </button>
                {/each}
              </div>
            {/if}
            <button class="ip-connect-cancel" onclick={() => isConnecting = false}>Cancel</button>
          {:else}
            <button class="ip-connect-trigger" onclick={() => isConnecting = true}>
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                <line x1="12" y1="5" x2="12" y2="19"/>
                <line x1="5" y1="12" x2="19" y2="12"/>
              </svg>
              Connect to...
            </button>
          {/if}
        </section>
      {/if}

      <!-- Metadata -->
      {#if displayMetadata(node.metadata).length > 0}
        <section class="ip-section">
          <h4 class="ip-section-title">Metadata</h4>
          <div class="ip-meta-table">
            {#each displayMetadata(node.metadata) as [key, value]}
              <div class="ip-meta-row">
                <span class="ip-meta-label">{key}</span>
                <span class="ip-meta-value">{value}</span>
              </div>
            {/each}
          </div>
        </section>
      {/if}

    </div>
  {:else}
    <!-- ── No Node Selected — Focus Summary ── -->
    <div class="ip-scroll">
      <div class="ip-summary">
        <h3 class="ip-summary-title">Focus Overview</h3>

        <div class="ip-summary-stats">
          <div class="ip-stat">
            <span class="ip-stat-value">{totalNodes}</span>
            <span class="ip-stat-label">Nodes</span>
          </div>
          <div class="ip-stat">
            <span class="ip-stat-value">{totalEdges}</span>
            <span class="ip-stat-label">Edges</span>
          </div>
        </div>

        <!-- Confidence distribution -->
        <div class="ip-dist-section">
          <h4 class="ip-section-title">Confidence Distribution</h4>
          {#each Object.entries(confidenceDistribution()) as [level, count]}
            <div class="ip-dist-row">
              <span class="ip-dist-label">{CONFIDENCE_LABELS[level as ConfidenceLevel]}</span>
              <span class="ip-dist-count">{count}</span>
            </div>
          {/each}
        </div>

        <!-- Node type distribution -->
        <div class="ip-dist-section">
          <h4 class="ip-section-title">Node Types</h4>
          {#each Object.entries(nodeTypeDistribution()) as [type, count]}
            <div class="ip-dist-row">
              <span
                class="ip-node-dot"
                style="background: {NODE_TYPE_COLORS[type as NodeType]}"
              ></span>
              <span class="ip-dist-label">{NODE_TYPE_LABELS[type as NodeType]}</span>
              <span class="ip-dist-count">{count}</span>
            </div>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .ip {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
    background: var(--bg-secondary);
    border-left: 1px solid var(--glass-border);
  }

  .ip-scroll {
    flex: 1;
    overflow-y: auto;
    padding: 16px;
  }

  /* ── Header ── */
  .ip-header {
    margin-bottom: 16px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--glass-border);
  }

  .ip-name {
    margin: 0 0 8px;
    padding: 0;
    background: none;
    border: none;
    text-align: left;
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.3;
  }

  .ip-badges {
    display: flex;
    gap: 6px;
    margin-bottom: 10px;
  }

  .ip-type-badge {
    padding: 3px 8px;
    border-radius: 4px;
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  /* ── Confidence meter ── */
  .ip-confidence {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .ip-confidence-label {
    font-size: 0.7rem;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .ip-confidence-bar {
    flex: 1;
    height: 4px;
    background: var(--bg-tertiary);
    border-radius: 2px;
    overflow: hidden;
  }

  .ip-confidence-fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.3s ease;
  }

  .ip-confidence-pct {
    font-size: 0.7rem;
    font-weight: 600;
    color: var(--text-secondary);
    min-width: 30px;
    text-align: right;
  }

  /* ── Sections ── */
  .ip-section {
    margin-bottom: 16px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--glass-border);
  }

  .ip-section:last-child {
    border-bottom: none;
  }

  .ip-section-title {
    margin: 0 0 10px;
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .ip-empty {
    font-size: 0.8rem;
    color: var(--text-muted);
    font-style: italic;
    margin: 0;
  }

  /* ── Provenance ── */
  .ip-provenance-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 8px;
  }

  .ip-provenance-item {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    font-size: 0.8rem;
    color: var(--accent-primary);
    cursor: pointer;
    transition: background 0.12s;
  }

  .ip-provenance-item:hover {
    background: var(--bg-hover);
  }

  .ip-provenance-source {
    display: flex;
    gap: 6px;
    margin-top: 6px;
  }

  /* ── Evidence list ── */
  .ip-evidence-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .ip-evidence-item {
    padding: 8px 10px;
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 6px;
  }

  .ip-evidence-item.supports {
    border-left: 3px solid var(--accent-success);
  }

  .ip-evidence-item.contradicts {
    border-left: 3px solid var(--accent-danger);
  }

  .ip-evidence-top {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
  }

  .ip-rel-badge {
    font-size: 0.6rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 3px;
    background: var(--glass-border-glow);
    color: var(--text-secondary);
  }

  .ip-direction-badge {
    font-size: 0.6rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .ip-evidence-node {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 0;
    background: none;
    border: none;
    font-size: 0.8rem;
    color: var(--accent-primary);
    cursor: pointer;
  }

  .ip-evidence-node:hover {
    text-decoration: underline;
  }

  .ip-node-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .ip-evidence-confidence {
    font-size: 0.7rem;
    color: var(--text-muted);
    margin-top: 4px;
  }

  /* ── Related nodes ── */
  .ip-related-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .ip-related-item {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    background: none;
    border: none;
    border-radius: 4px;
    cursor: pointer;
    transition: background 0.12s;
  }

  .ip-related-item:hover {
    background: var(--bg-hover);
  }

  .ip-related-name {
    flex: 1;
    font-size: 0.8rem;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .ip-related-type {
    font-size: 0.65rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  /* ── Metadata ── */
  .ip-meta-table {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ip-meta-row {
    display: flex;
    gap: 8px;
    padding: 4px 0;
    border-bottom: 1px solid var(--glass-border);
  }

  .ip-meta-row:last-child {
    border-bottom: none;
  }

  .ip-meta-label {
    font-size: 0.7rem;
    font-weight: 600;
    color: var(--text-muted);
    min-width: 80px;
    flex-shrink: 0;
  }

  .ip-meta-value {
    font-size: 0.75rem;
    color: var(--text-secondary);
    word-break: break-word;
  }

  /* ── Summary view (no node selected) ── */
  .ip-summary {
    padding: 8px 0;
  }

  .ip-summary-title {
    margin: 0 0 16px;
    font-size: 0.9rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .ip-summary-stats {
    display: flex;
    gap: 24px;
    margin-bottom: 20px;
  }

  .ip-stat {
    display: flex;
    flex-direction: column;
    align-items: center;
  }

  .ip-stat-value {
    font-size: 1.5rem;
    font-weight: 700;
    color: var(--text-primary);
  }

  .ip-stat-label {
    font-size: 0.7rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .ip-dist-section {
    margin-bottom: 16px;
  }

  .ip-dist-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 0;
  }

  .ip-dist-label {
    flex: 1;
    font-size: 0.8rem;
    color: var(--text-secondary);
  }

  .ip-dist-count {
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--text-primary);
    min-width: 24px;
    text-align: right;
  }

  /* ── Header top row (name + delete) ── */
  .ip-header-top {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-bottom: 8px;
  }

  .ip-name.editable {
    cursor: text;
    border-bottom: 1px dashed transparent;
    transition: border-color 0.15s;
  }

  .ip-name.editable:hover {
    border-bottom-color: var(--text-muted);
  }

  .ip-name-input {
    flex: 1;
    margin: 0;
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    background: var(--bg-primary);
    border: 1px solid var(--accent-primary);
    border-radius: 4px;
    padding: 2px 6px;
    outline: none;
    line-height: 1.3;
  }

  /* ── Delete node button ── */
  .ip-delete-btn {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: all 0.15s;
  }

  .ip-delete-btn:hover {
    border-color: var(--accent-danger);
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 8%, transparent);
  }

  .ip-delete-btn.confirm {
    border-color: var(--accent-danger);
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
    animation: pulse-border 0.6s ease-in-out infinite alternate;
  }

  @keyframes pulse-border {
    from { border-color: color-mix(in srgb, var(--accent-danger) 50%, transparent); }
    to { border-color: var(--accent-danger); }
  }

  /* ── Edge delete button ── */
  .ip-edge-delete-btn {
    margin-left: auto;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    padding: 0;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    opacity: 0;
    transition: all 0.12s;
  }

  .ip-evidence-item:hover .ip-edge-delete-btn {
    opacity: 1;
  }

  .ip-edge-delete-btn:hover {
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 10%, transparent);
  }

  .ip-edge-delete-btn.confirm {
    opacity: 1;
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
  }

  /* ── Connect-to section ── */
  .ip-connect-trigger {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 8px 10px;
    border: 1px dashed var(--glass-border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.8rem;
    cursor: pointer;
    transition: all 0.12s;
  }

  .ip-connect-trigger:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 6%, transparent);
  }

  .ip-connect-controls {
    margin-bottom: 8px;
  }

  .ip-connect-select {
    width: 100%;
    padding: 5px 8px;
    border: 1px solid var(--glass-border);
    border-radius: 4px;
    background: var(--bg-primary);
    color: var(--text-primary);
    font-size: 0.75rem;
    outline: none;
  }

  .ip-connect-list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 200px;
    overflow-y: auto;
    margin-bottom: 8px;
  }

  .ip-connect-item {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    background: none;
    border: 1px solid transparent;
    border-radius: 4px;
    cursor: pointer;
    transition: all 0.12s;
  }

  .ip-connect-item:hover {
    background: color-mix(in srgb, var(--accent-primary) 8%, transparent);
    border-color: var(--accent-primary);
  }

  .ip-connect-name {
    flex: 1;
    font-size: 0.8rem;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
  }

  .ip-connect-type {
    font-size: 0.65rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .ip-connect-cancel {
    display: block;
    width: 100%;
    padding: 5px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.72rem;
    cursor: pointer;
    transition: color 0.12s;
  }

  .ip-connect-cancel:hover {
    color: var(--text-secondary);
  }
</style>
