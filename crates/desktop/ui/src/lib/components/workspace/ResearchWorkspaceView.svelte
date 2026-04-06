<script lang="ts">
  import { onMount } from 'svelte';
  import type { Focus, KgNode, KgEdge } from '../../types/focus';
  import type { InvestigationDepth } from '../../types/investigation';
  import { fetchFocus, fetchKgNodes, fetchKgEdges, fetchFocusInquiries, createKgNode, createKgEdge } from '../../api/focus';
  import { streamInquiry } from '../../api/inquiry';
  import KnowledgeGraphCanvas from '../focus/KnowledgeGraphCanvas.svelte';
  import ResearchDesk from '../focus/ResearchDesk.svelte';
  import MatrixView from '../focus/MatrixView.svelte';
  import FocusTimelineView from '../focus/FocusTimelineView.svelte';
  import InspectorPanel from '../focus/InspectorPanel.svelte';
  import InquiryThreadBar from '../focus/InquiryThreadBar.svelte';
  import InquiryView from '../investigation/InquiryView.svelte';
  import { inquiryStore } from '../../stores/inquiries.svelte';
  import { focusStore } from '../../stores/focuses.svelte';
  import EntityProposalModal from '../focus/EntityProposalModal.svelte';
  import AddNodeModal from '../focus/AddNodeModal.svelte';
  import { extractEntitiesFromResult, extractEntitiesFromChat, type ProposedEntity, type ProposedRelationship } from '../../utils/extractEntities';
  import { focusSelection, type FocusViewMode } from '../../stores/focusSelection.svelte';
  import type { KgNodeType } from '../../types/focus';

  // ── Props ──
  interface Props {
    focusId: string;
    /** Initial entity proposals from escalation (shown on first mount). */
    initialProposedEntities?: ProposedEntity[];
    /** Initial relationship proposals from escalation. */
    initialProposedRelationships?: ProposedRelationship[];
    onNotFound?: () => void;
    /** Called after initial proposals have been consumed (shown in modal). */
    onProposalsConsumed?: () => void;
  }

  let { focusId, initialProposedEntities = [], initialProposedRelationships = [], onNotFound, onProposalsConsumed }: Props = $props();

  // ── State ──
  let focus: Focus | null = $state(null);
  let kgNodes: KgNode[] = $state([]);
  let kgEdges: KgEdge[] = $state([]);
  let linkedInquiries: { id: string; title: string; nodeCount: number }[] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);

  // Inquiry drawer state
  let activeInquiryId: string | null = $state(null);
  let isDrawerOpen = $state(false);

  // Entity proposal state
  let showProposal = $state(false);
  let proposedEntities: ProposedEntity[] = $state([]);
  let proposedRelationships: ProposedRelationship[] = $state([]);

  // Add node modal state
  let showAddNode = $state(false);

  // Track result message IDs we've already processed to avoid re-triggering
  let processedResultIds = new Set<string>();

  // Track abort functions for drawer inquiries
  let activeAborts = new Map<string, () => void>();

  // Title editing
  let isEditingTitle = $state(false);
  let editTitle = $state('');

  // ── Store-driven view mode and selection ──
  let viewMode = $derived(focusSelection.activeView);
  let selectedNodeId = $derived(focusSelection.selectedNodeId);

  // ── Derived ──
  let selectedNode = $derived(
    selectedNodeId ? kgNodes.find(n => n.id === selectedNodeId) ?? null : null
  );

  // Inquiries linked to the selected node (by provenance_id)
  let nodeLinkedInquiries = $derived(
    selectedNode
      ? linkedInquiries.filter(inq =>
          kgNodes.some(n =>
            n.provenance_id === inq.id &&
            (n.id === selectedNodeId ||
              kgEdges.some(e =>
                (e.from_node_id === selectedNodeId && e.to_node_id === n.id) ||
                (e.to_node_id === selectedNodeId && e.from_node_id === n.id)
              )
            )
          )
        )
      : linkedInquiries
  );

  // Active inquiry object for the drawer
  let activeInquiry = $derived(
    activeInquiryId
      ? inquiryStore.inquiries.find(i => i.id === activeInquiryId) ?? null
      : null
  );

  // Inquiries in simplified format for view components
  let linkedInquiriesSimple = $derived(
    linkedInquiries.map(inq => ({ id: inq.id, title: inq.title }))
  );

  // ── Watch active inquiry for completed results and chat responses ──
  $effect(() => {
    if (!activeInquiry) return;
    const messages = activeInquiry.messages;
    for (const msg of messages) {
      if (processedResultIds.has(msg.id)) continue;
      if (msg.kind === 'result') {
        processedResultIds.add(msg.id);
        handleInquiryResult(msg.result as unknown as Record<string, unknown>);
      } else if (msg.kind === 'chat' && msg.text && !msg.isStreaming) {
        processedResultIds.add(msg.id);
        handleChatComplete(msg.text, msg.sources || []);
      }
    }
  });

  // ── Show initial proposals from escalation ──
  $effect(() => {
    if (initialProposedEntities.length > 0 && !showProposal) {
      proposedEntities = [...initialProposedEntities];
      proposedRelationships = [...initialProposedRelationships];
      showProposal = true;
      onProposalsConsumed?.();
    }
  });

  // ── Data Fetching ──
  async function loadFocusData() {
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
        // Focus no longer exists — remove stale entry and navigate away
        focusStore.removeLocal(focusId);
        onNotFound?.();
        return;
      }
      error = msg || 'Failed to load focus data';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    loadFocusData();
  });

  // ── Handlers ──
  function handleSelectNode(id: string | null) {
    focusSelection.selectNode(id);
  }

  function handleViewToggle(mode: FocusViewMode) {
    focusSelection.setActiveView(mode);
  }

  function handleNavigateToNode(id: string) {
    focusSelection.selectNode(id);
  }

  function handleNavigateToInquiry(id: string) {
    activeInquiryId = id;
    isDrawerOpen = true;
  }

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
      await loadFocusData();
    } catch (e) {
      console.error('[ResearchWorkspace] Failed to link inquiry to focus:', e);
    }
  }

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
        console.error('[ResearchWorkspace] Failed to save title:', e);
      }
    }
    isEditingTitle = false;
  }

  function handleTitleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') handleTitleSave();
    if (e.key === 'Escape') isEditingTitle = false;
  }

  function handleInquiryResult(result: Record<string, unknown>) {
    const { entities, relationships } = extractEntitiesFromResult(result as any);
    if (entities.length > 0) {
      proposedEntities = entities;
      proposedRelationships = relationships;
      showProposal = true;
    }
  }

  function handleChatComplete(text: string, sources: Array<{ url: string; title: string; snippet?: string }>) {
    const { entities, relationships } = extractEntitiesFromChat(text, sources);
    if (entities.length > 0) {
      proposedEntities = entities;
      proposedRelationships = relationships;
      showProposal = true;
    }
  }

  async function handleProposalConfirm(
    selectedEntities: ProposedEntity[],
    relationships: ProposedRelationship[]
  ) {
    showProposal = false;

    // Create nodes, collecting tempId → real id mapping
    const idMap = new Map<string, string>();

    for (const entity of selectedEntities) {
      try {
        const node = await createKgNode(focusId, {
          label: entity.label,
          node_type: entity.nodeType,
          display_name: entity.displayName,
          confidence_score: entity.confidenceScore,
          confidence_level: entity.confidenceLevel,
          provenance_type: 'inquiry',
          provenance_id: activeInquiryId,
          metadata: { source_text: entity.sourceText },
        });
        idMap.set(entity.tempId, node.id);
      } catch (e) {
        console.error('Failed to create node:', e);
      }
    }

    // Create edges
    for (const rel of relationships) {
      const fromId = idMap.get(rel.fromTempId);
      const toId = idMap.get(rel.toTempId);
      if (fromId && toId) {
        try {
          await createKgEdge(focusId, {
            from_node_id: fromId,
            to_node_id: toId,
            relationship_type: rel.relationshipType,
            confidence_score: rel.confidenceScore,
            provenance_type: 'inquiry',
            provenance_id: activeInquiryId,
          });
        } catch (e) {
          console.error('Failed to create edge:', e);
        }
      }
    }

    // Reload KG data
    await loadFocusData();
  }

  // ── Drawer inquiry handlers ──
  function handleDrawerFollowUp(query: string, _depth: InvestigationDepth) {
    if (!activeInquiryId) return;
    const inquiryId = activeInquiryId;

    // Add query message
    inquiryStore.addMessage(inquiryId, {
      kind: 'query',
      id: 'q_' + Date.now(),
      query,
      ts: Date.now(),
    });

    // Add streaming chat placeholder
    const chatId = 'chat_' + Date.now();
    inquiryStore.addMessage(inquiryId, {
      kind: 'chat',
      id: chatId,
      text: '',
      sources: [],
      ts: Date.now(),
      isStreaming: true,
    });

    const lang = navigator.language;
    const { abort, done } = streamInquiry(
      query,
      {
        onStart(serverInquiryId) {
          inquiryStore.updateInquiryId(inquiryId, serverInquiryId);
          if (activeInquiryId === inquiryId) {
            activeInquiryId = serverInquiryId;
          }
        },
        onSearchResults() {},
        onChunk(text) {
          const inq = inquiryStore.inquiries.find(i => i.id === (activeInquiryId ?? inquiryId));
          const chatMsg = inq?.messages.find(m => m.id === chatId);
          if (chatMsg && chatMsg.kind === 'chat') {
            inquiryStore.addMessage(activeInquiryId ?? inquiryId, {
              ...chatMsg,
              text: chatMsg.text + text,
            });
          }
        },
        onComplete(response, sources) {
          const currentId = activeInquiryId ?? inquiryId;
          const inq = inquiryStore.inquiries.find(i => i.id === currentId);
          const chatMsg = inq?.messages.find(m => m.id === chatId);
          if (chatMsg && chatMsg.kind === 'chat') {
            inquiryStore.addMessage(currentId, {
              ...chatMsg,
              text: response,
              sources: sources,
              isStreaming: false,
            });
          }
          activeAborts.delete(currentId);
        },
        onError(message) {
          const currentId = activeInquiryId ?? inquiryId;
          inquiryStore.addMessage(currentId, {
            kind: 'error',
            id: 'err_' + Date.now(),
            message,
            ts: Date.now(),
          });
          activeAborts.delete(currentId);
        },
      },
      lang,
    );

    activeAborts.set(inquiryId, abort);
    done.catch(() => activeAborts.delete(activeInquiryId ?? inquiryId));
  }

  function handleDrawerAbort(_investigationId: string) {
    if (!activeInquiryId) return;
    activeAborts.get(activeInquiryId)?.();
    activeAborts.delete(activeInquiryId);
    inquiryStore.setActiveInvestigation(activeInquiryId, null);
    inquiryStore.addMessage(activeInquiryId, {
      kind: 'error',
      id: 'abort_' + Date.now(),
      message: 'Investigation aborted.',
      ts: Date.now(),
    });
  }

  function handleDrawerRetry() {
    if (!activeInquiryId || !activeInquiry) return;
    const msgs = activeInquiry.messages;
    const lastQuery = [...msgs].reverse().find(m => m.kind === 'query');
    if (!lastQuery || lastQuery.kind !== 'query') return;
    inquiryStore.removeMessagesAfter(activeInquiryId, lastQuery.id);
    handleDrawerFollowUp(lastQuery.query, 'quick_check');
  }

  function handleDrawerNavigate(id: string, _type: 'inquiry' | 'research' | 'investigation') {
    handleNavigateToInquiry(id);
  }

  function handleProposalCancel() {
    showProposal = false;
    proposedEntities = [];
    proposedRelationships = [];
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
      await loadFocusData();
    } catch (e) {
      console.error('[Research] Failed to add node:', e);
    }
  }

  async function handleDeleteNode(nodeId: string) {
    try {
      await focusStore.deleteNode(focusId, nodeId);
      focusSelection.selectNode(null);
      await loadFocusData();
    } catch (e) {
      console.error('[Research] Failed to delete node:', e);
    }
  }

  async function handleUpdateNode(nodeId: string, updates: { label?: string; display_name?: string | null }) {
    try {
      await focusStore.updateNode(focusId, nodeId, updates);
      await loadFocusData();
    } catch (e) {
      console.error('[Research] Failed to update node:', e);
    }
  }

  async function handleDeleteEdge(edgeId: string) {
    try {
      await focusStore.deleteEdge(focusId, edgeId);
      await loadFocusData();
    } catch (e) {
      console.error('[Research] Failed to delete edge:', e);
    }
  }

  async function handleAddEdge(fromNodeId: string, toNodeId: string, relationshipType: string) {
    try {
      await focusStore.addEdge(focusId, {
        from_node_id: fromNodeId,
        to_node_id: toNodeId,
        relationship_type: relationshipType,
        confidence_score: 1.0,
        provenance_type: 'user',
      });
      await loadFocusData();
    } catch (e) {
      console.error('[Research] Failed to add edge:', e);
    }
  }
</script>

<div class="rfv">
  {#if loading}
    <div class="rfv-loading">
      <div class="rfv-spinner"></div>
      <span>Loading focus...</span>
    </div>
  {:else if error}
    <div class="rfv-error">
      <p>{error}</p>
      <button onclick={loadFocusData}>Retry</button>
    </div>
  {:else if focus}
    <!-- Top bar -->
    <div class="rfv-topbar">
      <div class="rfv-topbar-left">
        {#if isEditingTitle}
          <input
            class="rfv-title-input"
            bind:value={editTitle}
            onblur={handleTitleSave}
            onkeydown={handleTitleKeydown}
          />
        {:else}
          <h1 class="rfv-title" ondblclick={handleTitleEdit}>{focus.title}</h1>
        {/if}
        {#if focus.focus_statement}
          <span class="rfv-subtitle">{focus.focus_statement}</span>
        {/if}
      </div>
      <div class="rfv-topbar-right">
        <div class="rfv-view-toggle">
          <button
            class="rfv-view-btn"
            class:active={viewMode === 'desk'}
            onclick={() => handleViewToggle('desk')}
          >Desk</button>
          <button
            class="rfv-view-btn"
            class:active={viewMode === 'graph'}
            onclick={() => handleViewToggle('graph')}
          >Graph</button>
          <button
            class="rfv-view-btn"
            class:active={viewMode === 'matrix'}
            onclick={() => handleViewToggle('matrix')}
          >Matrix</button>
          <button
            class="rfv-view-btn"
            class:active={viewMode === 'timeline'}
            onclick={() => handleViewToggle('timeline')}
          >Timeline</button>
        </div>
      </div>
    </div>

    <!-- Main content area -->
    <div class="rfv-body" class:drawer-open={isDrawerOpen}>
      <!-- Primary view (left) -->
      <div class="rfv-graph">
        {#if viewMode === 'desk'}
          <ResearchDesk
            {focusId}
            nodes={kgNodes}
            edges={kgEdges}
            onSelectNode={handleSelectNode}
          />
        {:else if viewMode === 'graph'}
          <KnowledgeGraphCanvas
            nodes={kgNodes}
            edges={kgEdges}
            {selectedNodeId}
            onSelectNode={handleSelectNode}
            onRequestAddNode={handleRequestAddNode}
            linkedInquiries={linkedInquiriesSimple}
            highlightedInquiryIds={focusSelection.highlightedInquiryIds}
            onToggleInquiryHighlight={(id) => focusSelection.toggleInquiryHighlight(id)}
            onClearInquiryHighlights={() => focusSelection.clearInquiryHighlights()}
          />
        {:else if viewMode === 'matrix'}
          <MatrixView
            nodes={kgNodes}
            edges={kgEdges}
            {selectedNodeId}
            onSelectNode={handleSelectNode}
            linkedInquiries={linkedInquiriesSimple}
            highlightedNodeIds={focusSelection.highlightedNodeIds}
            highlightedInquiryIds={focusSelection.highlightedInquiryIds}
          />
        {:else if viewMode === 'timeline'}
          <FocusTimelineView
            nodes={kgNodes}
            edges={kgEdges}
            activities={[]}
            {selectedNodeId}
            onSelectNode={handleSelectNode}
            highlightedNodeIds={focusSelection.highlightedNodeIds}
            highlightedInquiryIds={focusSelection.highlightedInquiryIds}
          />
        {/if}
      </div>

      <!-- Inspector panel (right, fixed 320px) -->
      <div class="rfv-inspector">
        <InspectorPanel
          node={selectedNode}
          edges={kgEdges}
          allNodes={kgNodes}
          linkedInquiries={nodeLinkedInquiries}
          onNavigateToInquiry={handleNavigateToInquiry}
          onNavigateToNode={handleNavigateToNode}
          onDeleteNode={handleDeleteNode}
          onUpdateNode={handleUpdateNode}
          onDeleteEdge={handleDeleteEdge}
          onAddEdge={handleAddEdge}
        />
      </div>
    </div>

    <!-- Inquiry drawer (slides up from bottom) -->
    {#if isDrawerOpen && activeInquiry}
      <div class="rfv-drawer">
        <InquiryView
          inquiry={activeInquiry}
          onFollowUp={handleDrawerFollowUp}
          onAbort={handleDrawerAbort}
          onRetry={handleDrawerRetry}
          onNavigate={handleDrawerNavigate}
        />
      </div>
    {/if}

    <!-- Thread bar (always at bottom) -->
    <InquiryThreadBar
      inquiries={linkedInquiries}
      {activeInquiryId}
      onSelectInquiry={handleSelectInquiry}
      onNewInquiry={handleNewInquiry}
      {isDrawerOpen}
    />

    {#if showProposal}
      <EntityProposalModal
        entities={proposedEntities}
        relationships={proposedRelationships}
        onConfirm={handleProposalConfirm}
        onCancel={handleProposalCancel}
      />
    {/if}

    {#if showAddNode}
      <AddNodeModal
        onConfirm={handleAddNodeConfirm}
        onCancel={() => showAddNode = false}
      />
    {/if}
  {/if}
</div>

<style>
  .rfv {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
  }

  /* ── Loading / Error ── */
  .rfv-loading, .rfv-error {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    gap: 12px;
    color: var(--text-muted);
    font-size: 0.9rem;
  }

  .rfv-error button {
    padding: 8px 16px;
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    background: var(--bg-secondary);
    color: var(--text-primary);
    cursor: pointer;
  }

  .rfv-spinner {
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
  .rfv-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 20px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
    min-height: 48px;
  }

  .rfv-topbar-left {
    display: flex;
    align-items: baseline;
    gap: 12px;
    flex: 1;
    min-width: 0;
  }

  .rfv-title {
    margin: 0;
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-primary);
    cursor: text;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rfv-title-input {
    margin: 0;
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-primary);
    background: var(--bg-secondary);
    border: 1px solid var(--accent-primary);
    border-radius: 4px;
    padding: 2px 8px;
    outline: none;
  }

  .rfv-subtitle {
    font-size: 0.8rem;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rfv-topbar-right {
    flex-shrink: 0;
  }

  .rfv-view-toggle {
    display: flex;
    gap: 2px;
    background: var(--bg-secondary);
    border-radius: 6px;
    padding: 2px;
    border: 1px solid var(--glass-border);
  }

  .rfv-view-btn {
    padding: 4px 12px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.75rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.12s;
  }

  .rfv-view-btn:hover:not(:disabled) {
    color: var(--text-primary);
  }

  .rfv-view-btn.active {
    background: var(--bg-primary);
    color: var(--text-primary);
    box-shadow: var(--shadow-sm);
  }

  .rfv-view-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  /* ── Body: graph + inspector ── */
  .rfv-body {
    display: flex;
    flex: 1;
    min-height: 0;
    overflow: hidden;
    transition: flex 0.3s ease;
  }

  .rfv-body.drawer-open {
    flex: 0.6;
  }

  .rfv-graph {
    flex: 1;
    min-width: 0;
    position: relative;
  }

  .rfv-inspector {
    width: 320px;
    flex-shrink: 0;
  }

  /* ── Drawer ── */
  .rfv-drawer {
    flex: 0 0 40vh;
    max-height: 40vh;
    overflow: hidden;
    border-top: 1px solid var(--glass-border);
    display: flex;
    flex-direction: column;
  }
</style>
