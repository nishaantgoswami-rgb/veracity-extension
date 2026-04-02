<script lang="ts">
  import { onMount } from 'svelte';
  import type { Focus, KgNode, KgEdge } from '../../types/focus';
  import type { EngineActivity } from '../../types/activity';
  import { fetchFocus, fetchKgNodes, fetchKgEdges, fetchFocusInquiries } from '../../api/focus';
  import { pauseEngine, resumeEngine, stopEngine } from '../../api/researcher-engine';
  import { showError } from '../../stores/notifications';
  import KnowledgeGraphCanvas from './KnowledgeGraphCanvas.svelte';
  import ActivityFeed from './ActivityFeed.svelte';
  import LifecycleStatusBadge from './LifecycleStatusBadge.svelte';
  import InquiryThreadBar from './InquiryThreadBar.svelte';
  import AddNodeModal from './AddNodeModal.svelte';
  import { focusStore } from '../../stores/focuses.svelte';
  import { inquiryStore } from '../../stores/inquiries.svelte';
  import type { KgNodeType } from '../../types/focus';

  // ── Props ──
  interface Props {
    focusId: string;
    onNotFound?: () => void;
  }

  let { focusId, onNotFound }: Props = $props();

  // ── State ──
  let focus: Focus | null = $state(null);
  let kgNodes: KgNode[] = $state([]);
  let kgEdges: KgEdge[] = $state([]);
  let linkedInquiries: { id: string; title: string; nodeCount: number }[] = $state([]);
  let activities: EngineActivity[] = $state([]);
  let reviewCount = $state(0);
  // reviewCount is kept in sync with unreviewed engine nodes via $effect below
  let loading = $state(true);
  let error: string | null = $state(null);

  // Panel state
  let rightPanel: 'activity' | 'inspector' = $state('activity');
  let selectedNodeId: string | null = $state(null);

  // Inquiry drawer state
  let activeInquiryId: string | null = $state(null);
  let isDrawerOpen = $state(false);

  // Title editing state
  let isEditingTitle = $state(false);
  let editTitle = $state('');

  // Add node modal state
  let showAddNode = $state(false);

  // Inline label editing state
  let isEditingNodeLabel = $state(false);
  let editNodeLabel = $state('');

  // Delete confirmation state
  let confirmDeleteNodeId: string | null = $state(null);

  // Engine status (mapped to LifecycleStatusBadge-compatible values)
  type LifecycleStatus = 'active' | 'synthesizing' | 'dormant' | 'concluded';
  let engineStatus: LifecycleStatus = $state('dormant');
  let pendingEngineAction: 'pause' | 'resume' | 'stop' | null = $state(null);

  // ── Derived ──
  let selectedNode = $derived(
    selectedNodeId ? kgNodes.find(n => n.id === selectedNodeId) ?? null : null
  );

  // ── Helpers ──
  function mapEngineStatus(rawStatus: Focus['engine_status']): LifecycleStatus {
    if (rawStatus === 'active') return 'active';
    if (rawStatus === 'paused') return 'dormant';
    if (rawStatus === 'complete') return 'concluded';
    return 'dormant';
  }

  // ── Data Fetching ──
  async function loadData() {
    loading = true;
    error = null;
    try {
      const [focusData, nodes, edges, inquiries] = await Promise.all([
        fetchFocus(focusId),
        fetchKgNodes(focusId),
        fetchKgEdges(focusId),
        fetchFocusInquiries(focusId),
      ]);

      focus = focusData;
      engineStatus = mapEngineStatus(focusData.engine_status);
      kgNodes = nodes;
      kgEdges = edges;
      linkedInquiries = inquiries.map(inq => ({
        id: inq.id,
        title: inq.title,
        nodeCount: nodes.filter(n => n.provenance_id === inq.id).length,
      }));
    } catch (e) {
      const msg = e instanceof Error ? e.message : '';
      if (msg.includes('404')) {
        focusStore.removeLocal(focusId);
        onNotFound?.();
        return;
      }
      error = msg || 'Failed to load investigation data';
    } finally {
      loading = false;
    }

    // Auto-open the inquiry drawer when KG is empty but there are linked inquiries
    if (kgNodes.length === 0 && linkedInquiries.length > 0) {
      activeInquiryId = linkedInquiries[0].id;
      isDrawerOpen = true;
    }
  }

  onMount(() => {
    loadData();
  });

  // ── Node selection handlers ──
  function handleSelectNode(id: string | null) {
    selectedNodeId = id;
    if (id !== null) {
      rightPanel = 'inspector';
    }
  }

  function handleSwitchToActivity() {
    rightPanel = 'activity';
    selectedNodeId = null;
  }

  function handleSwitchToInspector() {
    if (selectedNode) {
      rightPanel = 'inspector';
    }
  }

  // ── Engine control handlers ──
  async function handlePause() {
    if (pendingEngineAction) return;
    pendingEngineAction = 'pause';
    try {
      await pauseEngine(focusId);
      engineStatus = 'dormant';
    } catch (e) {
      console.error('[Investigation] Failed to pause engine:', e);
      showError(e instanceof Error ? e.message : 'Failed to pause engine');
    } finally {
      pendingEngineAction = null;
    }
  }

  async function handleResume() {
    if (pendingEngineAction) return;
    pendingEngineAction = 'resume';
    try {
      await resumeEngine(focusId);
      engineStatus = 'active';
    } catch (e) {
      console.error('[Investigation] Failed to resume engine:', e);
      showError(e instanceof Error ? e.message : 'Failed to resume engine');
    } finally {
      pendingEngineAction = null;
    }
  }

  async function handleStop() {
    if (pendingEngineAction) return;
    pendingEngineAction = 'stop';
    try {
      await stopEngine(focusId);
      engineStatus = 'concluded';
    } catch (e) {
      console.error('[Investigation] Failed to stop engine:', e);
      showError(e instanceof Error ? e.message : 'Failed to stop engine');
    } finally {
      pendingEngineAction = null;
    }
  }

  // ── Derived: unreviewed engine nodes ──
  let unreviewedNodes = $derived(
    kgNodes.filter(n => n.provenance_type === 'engine' && !n.metadata?.reviewed)
  );

  // Keep reviewCount in sync with actual unreviewed nodes
  $effect(() => {
    reviewCount = unreviewedNodes.length;
  });

  // ── Review handler ──
  function handleReviewItem(_activityId: string) {
    // Navigate to the first unreviewed engine node (not activity)
    if (unreviewedNodes.length > 0) {
      selectedNodeId = unreviewedNodes[0].id;
      rightPanel = 'inspector';
    }
  }

  // ── Node review actions ──
  async function handleApproveNode() {
    if (!selectedNode || !focus) return;
    try {
      const existingMeta = selectedNode.metadata ?? {};
      await focusStore.updateNode(focus.id, selectedNode.id, {
        metadata: { ...existingMeta, reviewed: true },
      });
      // Refresh local state
      const updatedNode = { ...selectedNode, metadata: { ...existingMeta, reviewed: true } };
      kgNodes = kgNodes.map(n => n.id === updatedNode.id ? updatedNode : n);
    } catch (e) {
      console.error('[Investigation] Failed to approve node:', e);
    }
  }

  async function handleRejectNode() {
    if (!selectedNode || !focus) return;
    const nodeId = selectedNode.id;
    try {
      await focusStore.deleteNode(focus.id, nodeId);
      // Remove from local state and deselect
      kgNodes = kgNodes.filter(n => n.id !== nodeId);
      kgEdges = kgEdges.filter(e => e.from_node_id !== nodeId && e.to_node_id !== nodeId);
      selectedNodeId = null;
      rightPanel = 'activity';
    } catch (e) {
      console.error('[Investigation] Failed to reject node:', e);
    }
  }

  // ── Inquiry thread bar handlers ──
  function handleSelectInquiry(id: string) {
    if (id === activeInquiryId && isDrawerOpen) {
      isDrawerOpen = false;
    } else {
      activeInquiryId = id;
      isDrawerOpen = true;
    }
  }

  async function handleNewInquiry() {
    const newId = inquiryStore.createInquiry();
    activeInquiryId = newId;
    isDrawerOpen = true;
    // Link the new inquiry to this focus (both sides)
    inquiryStore.setFocusId(newId, focusId);
    try {
      await focusStore.linkInquiry(focusId, newId);
      // Refresh linked inquiries list
      await loadData();
    } catch (e) {
      console.error('[InvestigationFocus] Failed to link inquiry to focus:', e);
    }
  }

  // ── Title editing ──
  function handleTitleEdit() {
    if (!focus) return;
    editTitle = focus.title;
    isEditingTitle = true;
  }

  async function handleTitleSave() {
    if (focus && editTitle !== focus.title) {
      focus = { ...focus, title: editTitle };
      try {
        await focusStore.updateFocus(focusId, { title: editTitle });
      } catch (e) {
        console.error('[InvestigationFocus] Failed to save title:', e);
      }
    }
    isEditingTitle = false;
  }

  function handleTitleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') handleTitleSave();
    if (e.key === 'Escape') isEditingTitle = false;
  }

  // ── KG CRUD handlers ──
  function handleRequestAddNode() {
    showAddNode = true;
  }

  async function handleAddNodeConfirm(label: string, nodeType: KgNodeType) {
    showAddNode = false;
    try {
      await focusStore.addNode(focusId, {
        label,
        node_type: nodeType,
        display_name: label,
        confidence_score: 1.0,
        confidence_level: 'high',
        provenance_type: 'user',
        metadata: {},
      });
      await loadData();
    } catch (e) {
      console.error('[Investigation] Failed to add node:', e);
    }
  }

  async function handleDeleteNode() {
    if (!selectedNode) return;
    if (confirmDeleteNodeId === selectedNode.id) {
      try {
        await focusStore.deleteNode(focusId, selectedNode.id);
        selectedNodeId = null;
        confirmDeleteNodeId = null;
        await loadData();
      } catch (e) {
        console.error('[Investigation] Failed to delete node:', e);
      }
    } else {
      confirmDeleteNodeId = selectedNode.id;
    }
  }

  function startEditNodeLabel() {
    if (!selectedNode) return;
    editNodeLabel = selectedNode.display_name || selectedNode.label;
    isEditingNodeLabel = true;
  }

  async function saveNodeLabel() {
    if (!selectedNode) return;
    const trimmed = editNodeLabel.trim();
    if (trimmed && trimmed !== (selectedNode.display_name || selectedNode.label)) {
      try {
        await focusStore.updateNode(focusId, selectedNode.id, { label: trimmed, display_name: trimmed });
        await loadData();
      } catch (e) {
        console.error('[Investigation] Failed to update node:', e);
      }
    }
    isEditingNodeLabel = false;
  }

  function handleNodeLabelKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') saveNodeLabel();
    if (e.key === 'Escape') isEditingNodeLabel = false;
  }

  // Reset editing state when selected node changes
  $effect(() => {
    void selectedNodeId;
    isEditingNodeLabel = false;
    confirmDeleteNodeId = null;
  });
</script>

<div class="ifv">
  {#if loading}
    <div class="ifv-loading">
      <div class="ifv-spinner"></div>
      <span>Loading investigation...</span>
    </div>
  {:else if error}
    <div class="ifv-error">
      <p>{error}</p>
      <button onclick={loadData}>Retry</button>
    </div>
  {:else if focus}
    <!-- Top bar -->
    <div class="ifv-topbar">
      <div class="ifv-topbar-left">
        {#if isEditingTitle}
          <input
            class="ifv-title-input"
            bind:value={editTitle}
            onblur={handleTitleSave}
            onkeydown={handleTitleKeydown}
          />
        {:else}
          <h1 class="ifv-title" ondblclick={handleTitleEdit}>{focus.title}</h1>
        {/if}
        {#if focus.focus_statement}
          <span class="ifv-subtitle">{focus.focus_statement}</span>
        {/if}
      </div>

      <div class="ifv-topbar-center">
        <LifecycleStatusBadge status={engineStatus} />
      </div>

      <div class="ifv-topbar-right">
        {#if engineStatus === 'active'}
          <button class="ctrl-btn ctrl-btn--pause" onclick={handlePause} disabled={pendingEngineAction !== null}>Pause</button>
          <button class="ctrl-btn ctrl-btn--stop" onclick={handleStop} disabled={pendingEngineAction !== null}>Stop</button>
        {:else if engineStatus === 'dormant'}
          <button class="ctrl-btn ctrl-btn--resume" onclick={handleResume} disabled={pendingEngineAction !== null}>Resume</button>
          <button class="ctrl-btn ctrl-btn--stop" onclick={handleStop} disabled={pendingEngineAction !== null}>Stop</button>
        {:else if engineStatus === 'synthesizing'}
          <button class="ctrl-btn ctrl-btn--stop" onclick={handleStop} disabled={pendingEngineAction !== null}>Stop</button>
        {/if}
      </div>
    </div>

    <!-- Main content: graph + right panel -->
    <div class="ifv-body" class:drawer-open={isDrawerOpen}>
      <!-- Left: Knowledge Graph Canvas -->
      <div class="ifv-graph">
        <KnowledgeGraphCanvas
          nodes={kgNodes}
          edges={kgEdges}
          {selectedNodeId}
          onSelectNode={handleSelectNode}
          onRequestAddNode={handleRequestAddNode}
        />
      </div>

      <!-- Right: panel with tabs -->
      <div class="ifv-panel">
        <div class="panel-tabs">
          <button
            class="panel-tab"
            class:active={rightPanel === 'activity'}
            onclick={handleSwitchToActivity}
          >
            Activity
            {#if reviewCount > 0}
              <span class="review-badge">{reviewCount}</span>
            {/if}
          </button>
          <button
            class="panel-tab"
            class:active={rightPanel === 'inspector'}
            onclick={handleSwitchToInspector}
            disabled={!selectedNode}
          >
            Inspector
          </button>
        </div>

        <div class="panel-content">
          {#if rightPanel === 'activity'}
            <ActivityFeed
              {focusId}
              bind:activities
              bind:reviewCount
              onReviewItem={handleReviewItem}
            />
          {:else if rightPanel === 'inspector' && selectedNode}
            <div class="inspector">
              <div class="inspector-header">
                <div class="inspector-header-top">
                  {#if isEditingNodeLabel}
                    <input
                      class="inspector-label-input"
                      bind:value={editNodeLabel}
                      onblur={saveNodeLabel}
                      onkeydown={handleNodeLabelKeydown}
                    />
                  {:else}
                    <button
                      type="button"
                      class="inspector-label editable"
                      onclick={startEditNodeLabel}
                      title="Click to edit"
                    >{selectedNode.display_name || selectedNode.label}</button>
                  {/if}
                  <button
                    class="inspector-delete-btn"
                    class:confirm={confirmDeleteNodeId === selectedNode.id}
                    onclick={handleDeleteNode}
                    title={confirmDeleteNodeId === selectedNode.id ? 'Click again to confirm' : 'Delete node'}
                  >
                    {#if confirmDeleteNodeId === selectedNode.id}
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
                </div>
                <span
                  class="inspector-type"
                  data-type={selectedNode.node_type}
                >{selectedNode.node_type}</span>
              </div>
              <dl class="inspector-details">
                <div class="inspector-row">
                  <dt>Confidence</dt>
                  <dd>
                    <span class="conf-bar">
                      <span
                        class="conf-fill"
                        style="width: {Math.round(selectedNode.confidence_score * 100)}%"
                      ></span>
                    </span>
                    {Math.round(selectedNode.confidence_score * 100)}%
                  </dd>
                </div>
                <div class="inspector-row">
                  <dt>Provenance</dt>
                  <dd>
                    <span
                      class="provenance-badge"
                      class:engine={selectedNode.provenance_type === 'engine'}
                      class:user={selectedNode.provenance_type === 'user'}
                      class:inquiry={selectedNode.provenance_type === 'inquiry'}
                    >{selectedNode.provenance_type}</span>
                  </dd>
                </div>
                <div class="inspector-row">
                  <dt>Updated</dt>
                  <dd>{new Date(selectedNode.updated_at).toLocaleString()}</dd>
                </div>
                {#if selectedNode.provenance_type === 'engine' && !selectedNode.metadata?.reviewed}
                  <div class="inspector-row inspector-review-notice">
                    <dt>Review</dt>
                    <dd>
                      <span class="needs-review">Needs review</span>
                      <button
                        class="review-action-btn review-action-btn--approve"
                        onclick={handleApproveNode}
                        title="Approve this node"
                      >
                        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                          <polyline points="3,8 6.5,12 13,4"/>
                        </svg>
                      </button>
                      <button
                        class="review-action-btn review-action-btn--reject"
                        onclick={handleRejectNode}
                        title="Reject and remove this node"
                      >
                        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                          <line x1="4" y1="4" x2="12" y2="12"/>
                          <line x1="12" y1="4" x2="4" y2="12"/>
                        </svg>
                      </button>
                    </dd>
                  </div>
                {:else if selectedNode.provenance_type === 'engine' && selectedNode.metadata?.reviewed}
                  <div class="inspector-row inspector-review-notice">
                    <dt>Review</dt>
                    <dd><span class="reviewed-badge">Approved</span></dd>
                  </div>
                {/if}
              </dl>
            </div>
          {:else}
            <div class="panel-empty">
              <p>Select a node to inspect it</p>
            </div>
          {/if}
        </div>
      </div>
    </div>

    {#if showAddNode}
      <AddNodeModal
        onConfirm={handleAddNodeConfirm}
        onCancel={() => showAddNode = false}
      />
    {/if}

    <!-- Inquiry thread bar (always at bottom) -->
    <InquiryThreadBar
      inquiries={linkedInquiries}
      {activeInquiryId}
      onSelectInquiry={handleSelectInquiry}
      onNewInquiry={handleNewInquiry}
      {isDrawerOpen}
    />
  {/if}
</div>

<style>
  .ifv {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }

  /* ── Loading / Error ── */
  .ifv-loading,
  .ifv-error {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    gap: 12px;
    color: var(--text-muted);
    font-size: 0.9rem;
  }

  .ifv-error button {
    padding: 8px 16px;
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    background: var(--bg-secondary);
    color: var(--text-primary);
    cursor: pointer;
  }

  .ifv-spinner {
    width: 24px;
    height: 24px;
    border: 2px solid var(--glass-border);
    border-top-color: var(--accent-primary);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  /* ── Top bar ── */
  .ifv-topbar {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 20px;
    border-bottom: 1px solid var(--glass-border);
    background: var(--bg-secondary);
    flex-shrink: 0;
    min-height: 52px;
  }

  .ifv-topbar-left {
    display: flex;
    align-items: baseline;
    gap: 10px;
    flex: 1;
    min-width: 0;
  }

  .ifv-topbar-center {
    flex-shrink: 0;
  }

  .ifv-topbar-right {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-shrink: 0;
  }

  .ifv-title {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 600;
    color: var(--text-primary);
    cursor: text;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ifv-title-input {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 600;
    color: var(--text-primary);
    background: var(--bg-secondary);
    border: 1px solid var(--accent-primary);
    border-radius: 4px;
    padding: 2px 8px;
    outline: none;
  }

  .ifv-subtitle {
    font-size: 0.8rem;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex-shrink: 1;
  }

  /* ── Engine control buttons ── */
  .ctrl-btn {
    padding: 5px 14px;
    border-radius: 6px;
    border: 1px solid transparent;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
    transition: background 0.15s, border-color 0.15s;
    letter-spacing: 0.02em;
  }

  .ctrl-btn--pause {
    background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
    border-color: color-mix(in srgb, var(--accent-warning) 35%, transparent);
    color: var(--accent-warning);
  }

  .ctrl-btn--pause:hover {
    background: color-mix(in srgb, var(--accent-warning) 22%, transparent);
    border-color: color-mix(in srgb, var(--accent-warning) 55%, transparent);
  }

  .ctrl-btn--resume {
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
    border-color: color-mix(in srgb, var(--accent-success) 35%, transparent);
    color: var(--accent-success);
  }

  .ctrl-btn--resume:hover {
    background: color-mix(in srgb, var(--accent-success) 22%, transparent);
    border-color: color-mix(in srgb, var(--accent-success) 55%, transparent);
  }

  .ctrl-btn--stop {
    background: color-mix(in srgb, var(--accent-danger) 10%, transparent);
    border-color: color-mix(in srgb, var(--accent-danger) 30%, transparent);
    color: var(--accent-danger);
  }

  .ctrl-btn--stop:hover {
    background: color-mix(in srgb, var(--accent-danger) 20%, transparent);
    border-color: color-mix(in srgb, var(--accent-danger) 50%, transparent);
  }

  /* ── Body: graph + panel ── */
  .ifv-body {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    transition: flex 0.3s ease;
  }

  .ifv-body.drawer-open {
    flex: 0.6;
  }

  .ifv-graph {
    flex: 1;
    min-width: 0;
    position: relative;
  }

  .ifv-panel {
    width: 380px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--glass-border);
    background: var(--bg-secondary);
    overflow: hidden;
  }

  /* ── Panel tabs ── */
  .panel-tabs {
    display: flex;
    gap: 0;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
    padding: 0 8px;
  }

  .panel-tab {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 10px 14px;
    background: none;
    border: none;
    border-bottom: 2px solid transparent;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-muted);
    cursor: pointer;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    transition: color 0.15s, border-color 0.15s;
    margin-bottom: -1px;
  }

  .panel-tab:hover:not(:disabled) {
    color: var(--text-secondary);
  }

  .panel-tab.active {
    color: var(--text-primary);
    border-bottom-color: var(--accent-primary);
  }

  .panel-tab:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  /* ── Review badge ── */
  .review-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--accent-warning) 20%, transparent);
    color: var(--accent-warning);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0;
  }

  /* ── Panel content ── */
  .panel-content {
    flex: 1;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .panel-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: var(--text-muted);
    font-size: 12px;
    font-style: italic;
  }

  /* ── Inspector ── */
  .inspector {
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 16px;
    overflow-y: auto;
  }

  .inspector-header {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-bottom: 16px;
  }

  .inspector-header-top {
    display: flex;
    align-items: flex-start;
    gap: 8px;
  }

  .inspector-label {
    margin: 0;
    padding: 0;
    background: none;
    border: none;
    text-align: left;
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.3;
    word-break: break-word;
    flex: 1;
  }

  .inspector-label.editable {
    cursor: text;
    border-bottom: 1px dashed transparent;
    transition: border-color 0.15s;
  }

  .inspector-label.editable:hover {
    border-bottom-color: var(--text-muted);
  }

  .inspector-label-input {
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

  .inspector-delete-btn {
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

  .inspector-delete-btn:hover {
    border-color: var(--accent-danger);
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 8%, transparent);
  }

  .inspector-delete-btn.confirm {
    border-color: var(--accent-danger);
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
  }

  .inspector-type {
    flex-shrink: 0;
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 3px 8px;
    border-radius: 4px;
    background: var(--glass-border-light);
    color: var(--text-muted);
  }

  .inspector-type[data-type="entity"] { color: #7AB8E6; background: color-mix(in srgb, #7AB8E6 12%, transparent); }
  .inspector-type[data-type="concept"] { color: #E6C97A; background: color-mix(in srgb, #E6C97A 12%, transparent); }
  .inspector-type[data-type="claim"] { color: #7AE6A0; background: color-mix(in srgb, #7AE6A0 12%, transparent); }
  .inspector-type[data-type="source"] { color: #E67A7A; background: color-mix(in srgb, #E67A7A 12%, transparent); }
  .inspector-type[data-type="event"] { color: #C97AE6; background: color-mix(in srgb, #C97AE6 12%, transparent); }

  .inspector-details {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .inspector-row {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .inspector-row dt {
    flex-shrink: 0;
    width: 80px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }

  .inspector-row dd {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--text-secondary);
    flex: 1;
  }

  /* Confidence bar */
  .conf-bar {
    display: inline-block;
    width: 60px;
    height: 4px;
    background: var(--glass-border);
    border-radius: 2px;
    overflow: hidden;
    flex-shrink: 0;
  }

  .conf-fill {
    display: block;
    height: 100%;
    background: var(--accent-primary);
    border-radius: 2px;
    transition: width 0.3s ease;
  }

  /* Provenance badge */
  .provenance-badge {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 7px;
    border-radius: 4px;
  }

  .provenance-badge.engine {
    background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
    color: var(--accent-warning);
  }

  .provenance-badge.user {
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
    color: var(--accent-success);
  }

  .provenance-badge.inquiry {
    background: color-mix(in srgb, var(--accent-primary) 12%, transparent);
    color: var(--accent-primary);
  }

  /* Review notice */
  .inspector-review-notice {
    margin-top: 4px;
    padding-top: 10px;
    border-top: 1px solid var(--glass-border);
  }

  .needs-review {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent-warning);
    background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-warning) 30%, transparent);
    padding: 2px 8px;
    border-radius: 4px;
  }

  .reviewed-badge {
    font-size: 11px;
    font-weight: 600;
    color: var(--accent-success);
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-success) 30%, transparent);
    padding: 2px 8px;
    border-radius: 4px;
  }

  /* ── Review action buttons ── */
  .review-action-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 1px solid transparent;
    border-radius: 4px;
    background: transparent;
    cursor: pointer;
    transition: background 0.15s, border-color 0.15s, color 0.15s;
    flex-shrink: 0;
  }

  .review-action-btn svg {
    width: 14px;
    height: 14px;
  }

  .review-action-btn--approve {
    color: var(--accent-success);
    border-color: color-mix(in srgb, var(--accent-success) 30%, transparent);
  }

  .review-action-btn--approve:hover {
    background: color-mix(in srgb, var(--accent-success) 18%, transparent);
    border-color: color-mix(in srgb, var(--accent-success) 55%, transparent);
  }

  .review-action-btn--reject {
    color: var(--accent-danger);
    border-color: color-mix(in srgb, var(--accent-danger) 30%, transparent);
  }

  .review-action-btn--reject:hover {
    background: color-mix(in srgb, var(--accent-danger) 18%, transparent);
    border-color: color-mix(in srgb, var(--accent-danger) 55%, transparent);
  }
</style>
