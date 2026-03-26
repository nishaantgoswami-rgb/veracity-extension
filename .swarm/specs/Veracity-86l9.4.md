# 86l9.4 — Build ResearchFocusView layout

## Overview

Complete rewrite of `ResearchWorkspaceView.svelte` to become the Scholar's Desk layout. Wires together KnowledgeGraphCanvas, InspectorPanel, and InquiryThreadBar with shared selection state. Fetches focus data from the API.

## Target File

Rewrite `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte` — delete ALL existing content and replace with the code below.

## Reference

- `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` (created in 86l9.1)
- `crates/desktop/ui/src/lib/components/focus/InspectorPanel.svelte` (created in 86l9.2)
- `crates/desktop/ui/src/lib/components/focus/InquiryThreadBar.svelte` (created in 86l9.3)
- `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte` — rendered inside the drawer
- `crates/desktop/ui/src/lib/stores/focuses.svelte.ts` (created in 86l9.5 — if not yet available, use local fetch calls)
- `crates/desktop/ui/src/lib/api/focus.ts` (created in 86l9.5)

## What To Do

### Props Change

The old component took `workspaceId: string`. The new component takes `focusId: string`.

Update `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` line that renders `<ResearchWorkspaceView>`:

Find:
```svelte
<ResearchWorkspaceView workspaceId={selectedId} />
```

Replace with:
```svelte
<ResearchWorkspaceView focusId={selectedId} />
```

## Exact Component (ResearchWorkspaceView.svelte)

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import type { Focus, KgNode, KgEdge } from '../../types/focus';
  import { fetchFocus, fetchKgNodes, fetchKgEdges, fetchFocusInquiries } from '../../api/focus';
  import KnowledgeGraphCanvas from '../focus/KnowledgeGraphCanvas.svelte';
  import InspectorPanel from '../focus/InspectorPanel.svelte';
  import InquiryThreadBar from '../focus/InquiryThreadBar.svelte';
  import InquiryView from '../investigation/InquiryView.svelte';
  import { inquiryStore } from '../../stores/inquiries.svelte';

  // ── Props ──
  interface Props {
    focusId: string;
  }

  let { focusId }: Props = $props();

  // ── State ──
  let focus: Focus | null = $state(null);
  let kgNodes: KgNode[] = $state([]);
  let kgEdges: KgEdge[] = $state([]);
  let linkedInquiries: { id: string; title: string; nodeCount: number }[] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);

  // Selection state — shared between graph and inspector
  let selectedNodeId: string | null = $state(null);

  // Inquiry drawer state
  let activeInquiryId: string | null = $state(null);
  let isDrawerOpen = $state(false);

  // View mode toggle (only Graph active in this phase)
  let viewMode: 'graph' | 'matrix' | 'timeline' = $state('graph');

  // Title editing
  let isEditingTitle = $state(false);
  let editTitle = $state('');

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
      error = e instanceof Error ? e.message : 'Failed to load focus data';
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    loadFocusData();
  });

  // ── Handlers ──
  function handleSelectNode(id: string | null) {
    selectedNodeId = id;
  }

  function handleNavigateToNode(id: string) {
    selectedNodeId = id;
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

  function handleNewInquiry() {
    const id = inquiryStore.createInquiry();
    activeInquiryId = id;
    isDrawerOpen = true;
    // TODO (86l9.6): link new inquiry to this focus
  }

  function handleTitleEdit() {
    if (!focus) return;
    editTitle = focus.title;
    isEditingTitle = true;
  }

  function handleTitleSave() {
    // TODO (86l9.5): call updateFocus API
    if (focus) {
      focus = { ...focus, title: editTitle };
    }
    isEditingTitle = false;
  }

  function handleTitleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') handleTitleSave();
    if (e.key === 'Escape') isEditingTitle = false;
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
          <button class="rfv-view-btn" class:active={viewMode === 'graph'} onclick={() => viewMode = 'graph'}>Graph</button>
          <button class="rfv-view-btn" disabled title="Coming soon">Matrix</button>
          <button class="rfv-view-btn" disabled title="Coming soon">Timeline</button>
        </div>
      </div>
    </div>

    <!-- Main content area -->
    <div class="rfv-body" class:drawer-open={isDrawerOpen}>
      <!-- Graph area (left) -->
      <div class="rfv-graph">
        <KnowledgeGraphCanvas
          nodes={kgNodes}
          edges={kgEdges}
          {selectedNodeId}
          onSelectNode={handleSelectNode}
        />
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
        />
      </div>
    </div>

    <!-- Inquiry drawer (slides up from bottom) -->
    {#if isDrawerOpen && activeInquiry}
      <div class="rfv-drawer">
        <InquiryView
          inquiry={activeInquiry}
          onFollowUp={() => {}}
          onAbort={() => {}}
          onRetry={() => {}}
          onNavigate={() => {}}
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
  {/if}
</div>

<style>
  .rfv {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
    background: var(--bg-primary);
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
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2);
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
```

## What NOT to Do

- Do NOT keep any of the old `ResearchWorkspaceView` code — this is a complete rewrite
- Do NOT rename the file — keep it at `crates/desktop/ui/src/lib/components/workspace/ResearchWorkspaceView.svelte`
- Do NOT make chat the primary surface — the knowledge graph canvas is the main area
- Do NOT show a global graph by default — KnowledgeGraphCanvas handles neighborhood highlighting
- Do NOT hide the graph when the drawer is open — it shrinks but remains visible
- Do NOT import `workspaceStore` — the new component uses the Focus API
- Do NOT make the inspector panel collapsible in this phase — it is always visible
- Do NOT add the search bar from the old component — the input lives inside InquiryView in the drawer

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui

# Check old workspace imports are gone
! grep -q "workspaceStore" src/lib/components/workspace/ResearchWorkspaceView.svelte && echo "GOOD: no workspaceStore"

# Check new imports present
grep "KnowledgeGraphCanvas" src/lib/components/workspace/ResearchWorkspaceView.svelte
grep "InspectorPanel" src/lib/components/workspace/ResearchWorkspaceView.svelte
grep "InquiryThreadBar" src/lib/components/workspace/ResearchWorkspaceView.svelte

# Check InvestigationWorkspace passes focusId
grep "focusId" src/lib/components/InvestigationWorkspace.svelte

# Type check
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
