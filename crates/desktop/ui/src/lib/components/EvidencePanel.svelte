<script lang="ts">
  import { getWorkspaceGraph, subscribeToGraphEvents } from '../api';
  import type { WorkspaceGraph, EvidenceLifecycleState } from '../types/kg';
  import GraphSyncBanner from './GraphSyncBanner.svelte';
  import EntityRelationships from './EntityRelationships.svelte';
  import EvidenceTimeline from './EvidenceTimeline.svelte';

  interface Props {
    workspaceId: string;
    /** Optional: if provided, the panel jumps to this entity on mount */
    initialEntityId?: string | null;
  }

  let { workspaceId, initialEntityId = null }: Props = $props();

  let graph = $state<WorkspaceGraph | null>(null);
  let loading = $state(true);
  let error: string | null = $state(null);
  let selectedEntityId = $state<string | null>(null);
  let activeTab: 'entities' | 'documents' | 'claims' = $state('entities');

  $effect(() => {
    selectedEntityId = initialEntityId;
  });

  async function loadGraph() {
    loading = true;
    error = null;
    try {
      graph = await getWorkspaceGraph(workspaceId);
    } catch (e) {
      error = e instanceof Error ? e.message : 'Failed to load workspace graph.';
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    loadGraph();
  });

  // SSE subscription
  $effect(() => {
    const unsubscribe = subscribeToGraphEvents(workspaceId, {
      onEvidenceAdded: () => {
        getWorkspaceGraph(workspaceId).then(g => { graph = g; }).catch(() => {});
      },
      onEvidenceStateChanged: (evt) => {
        if (!graph) return;
        graph = {
          ...graph,
          entities: graph.entities.map(e =>
            e.entity_id === evt.entity_id ? { ...e, lifecycle_state: evt.to } : e
          ),
        };
      },
      onGraphSync: (evt) => {
        if (!graph) return;
        graph = {
          ...graph,
          meta: { ...graph.meta, graph_lag_ms: evt.lag_ms, partial_graph: evt.pending_events > 0 },
        };
      },
    });
    return unsubscribe;
  });

  let sortedEntities = $derived(
    graph ? [...graph.entities].sort((a, b) =>
      new Date(b.created_at).getTime() - new Date(a.created_at).getTime()
    ) : []
  );

  let selectedEntity = $derived(
    selectedEntityId ? graph?.entities.find((entity) => entity.entity_id === selectedEntityId) ?? null : null
  );

  function lifecycleColor(state: EvidenceLifecycleState): string {
    switch (state) {
      case 'active': return 'var(--lifecycle-active)';
      case 'superseded': return 'var(--lifecycle-superseded)';
      case 'recontextualized': return 'var(--lifecycle-recontextualized)';
      default: return 'var(--lifecycle-retracted)';
    }
  }

  function formatRelTime(iso: string): string {
    try {
      const diff = Date.now() - new Date(iso).getTime();
      const mins = Math.floor(diff / 60000);
      if (mins < 60) return `${mins}m ago`;
      const hrs = Math.floor(mins / 60);
      if (hrs < 24) return `${hrs}h ago`;
      return `${Math.floor(hrs / 24)}d ago`;
    } catch {
      return iso;
    }
  }

  function formatDate(iso: string | null): string {
    if (!iso) return '—';
    try {
      return new Date(iso).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
    } catch {
      return iso;
    }
  }

  let showBanner = $derived(
    !!graph && (graph.meta.partial_graph || (graph.meta.graph_lag_ms !== null && graph.meta.graph_lag_ms > 0))
  );
</script>

<div class="ep">
  {#if showBanner && graph}
    <GraphSyncBanner
      partialGraph={graph.meta.partial_graph}
      lagMs={graph.meta.graph_lag_ms}
      degraded={graph.meta.graph_source === 'unavailable'}
    />
  {/if}

  <!-- Tab bar -->
  <div class="ep-tabs">
    <button
      class="rw-pill"
      class:active={activeTab === 'entities'}
      onclick={() => { activeTab = 'entities'; selectedEntityId = null; }}
    >
      Entities {graph ? `(${graph.entities.length})` : ''}
    </button>
    <button
      class="rw-pill"
      class:active={activeTab === 'documents'}
      onclick={() => { activeTab = 'documents'; selectedEntityId = null; }}
    >
      Documents {graph ? `(${graph.source_documents.length})` : ''}
    </button>
    <button
      class="rw-pill"
      class:active={activeTab === 'claims'}
      onclick={() => { activeTab = 'claims'; selectedEntityId = null; }}
    >
      Claims (coming soon)
    </button>
  </div>

  <!-- Body -->
  <div class="ep-body">
    {#if loading}
      <div class="ep-loading"><div class="spinner"></div></div>
    {:else if error}
      <p class="ep-error">{error}</p>
    {:else if activeTab === 'entities'}
      {#if selectedEntityId && selectedEntity}
        <!-- Detail view -->
        <div class="ep-detail">
          <button class="ep-back" onclick={() => { selectedEntityId = null; }}>
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M19 12H5M12 5l-7 7 7 7"/>
            </svg>
            Back to list
          </button>
          <div class="ep-entity-header">
            <span class="ep-entity-name">{selectedEntity.name}</span>
            <span
              class="ep-badge"
              style="color: {lifecycleColor(selectedEntity.lifecycle_state)}; border-color: {lifecycleColor(selectedEntity.lifecycle_state)}"
            >
              {selectedEntity.lifecycle_state}
            </span>
          </div>
          {#if selectedEntity.description}
            <p class="ep-entity-desc">{selectedEntity.description}</p>
          {/if}
          <div class="ep-sub-panels">
            <div class="ep-sub-panel">
              <EntityRelationships
                entityId={selectedEntityId}
                onSelectEntity={(id) => { selectedEntityId = id; }}
              />
            </div>
            <div class="ep-sub-panel">
              <EvidenceTimeline
                entityId={selectedEntityId}
                currentState={selectedEntity.lifecycle_state}
              />
            </div>
          </div>
        </div>
      {:else}
        <!-- Entity list -->
        {#if sortedEntities.length === 0}
          <p class="ep-empty">No entities in this workspace yet.</p>
        {:else}
          <ul class="ep-list">
            {#each sortedEntities as entity (entity.entity_id)}
              <li class="ep-row">
                <button class="ep-row-btn" onclick={() => { selectedEntityId = entity.entity_id; }}>
                  <span class="ep-row-name">{entity.name}</span>
                  <span
                    class="ep-badge"
                    style="color: {lifecycleColor(entity.lifecycle_state)}; border-color: {lifecycleColor(entity.lifecycle_state)}"
                  >
                    {entity.lifecycle_state}
                  </span>
                  <span class="ep-row-time">{formatRelTime(entity.created_at)}</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    {:else if activeTab === 'documents'}
      {#if !graph || graph.source_documents.length === 0}
        <p class="ep-empty">No documents in this workspace yet.</p>
      {:else}
        <ul class="ep-list">
          {#each graph.source_documents as doc (doc.document_id)}
            <li class="ep-row ep-row--doc">
              <a class="ep-doc-title" href={doc.url} target="_blank" rel="noopener noreferrer">
                {doc.title}
              </a>
              {#if doc.publisher}
                <span class="ep-doc-meta">{doc.publisher}</span>
              {/if}
              <span class="ep-doc-meta">{formatDate(doc.published_at)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    {:else}
      <p class="ep-empty">Claims extraction coming soon.</p>
    {/if}
  </div>
</div>

<style>
  .ep {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
  }

  .ep-tabs {
    display: flex;
    gap: 4px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
  }

  /* Reuse rw-pill class from ResearchWorkspace — scoped override */
  :global(.ep .rw-pill) {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 5px 10px;
    border: 1px solid var(--glass-border);
    border-radius: 20px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.75rem;
    font-family: var(--font-sans);
    cursor: pointer;
    transition: all var(--transition-fast);
    white-space: nowrap;
  }

  :global(.ep .rw-pill:hover) {
    border-color: var(--glass-border-hover);
    color: var(--text-primary);
  }

  :global(.ep .rw-pill.active) {
    border-color: var(--pill-accent, var(--accent-primary));
    background: var(--pill-bg, rgba(255, 255, 255, 0.12));
    color: var(--pill-accent, var(--accent-primary));
  }

  .ep-body {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }

  .ep-loading {
    display: flex;
    justify-content: center;
    padding: 24px;
  }

  .spinner {
    width: 24px;
    height: 24px;
    border: 2px solid var(--glass-border);
    border-top-color: var(--accent-primary);
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .ep-error {
    padding: 12px;
    font-size: 0.82rem;
    color: var(--accent-danger);
  }

  .ep-empty {
    padding: 24px 12px;
    font-size: 0.82rem;
    color: var(--text-muted);
    text-align: center;
  }

  .ep-list {
    list-style: none;
  }

  .ep-row {
    border-bottom: 1px solid var(--glass-border);
  }

  .ep-row-btn {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 10px 12px;
    background: none;
    border: none;
    cursor: pointer;
    text-align: left;
    transition: background var(--transition-fast);
  }

  .ep-row-btn:hover {
    background: var(--bg-hover);
  }

  .ep-row-name {
    flex: 1;
    font-size: 0.85rem;
    color: var(--text-primary);
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ep-badge {
    font-size: 0.6rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: var(--border-radius-sm);
    border: 1px solid currentColor;
    flex-shrink: 0;
  }

  .ep-row-time {
    font-size: 0.7rem;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .ep-row--doc {
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ep-doc-title {
    font-size: 0.85rem;
    color: var(--accent-primary);
    text-decoration: underline;
    text-underline-offset: 2px;
    word-break: break-word;
  }

  .ep-doc-title:hover {
    color: var(--accent-primary-hover);
  }

  .ep-doc-meta {
    font-size: 0.72rem;
    color: var(--text-muted);
  }

  /* Detail view */
  .ep-detail {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .ep-back {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: none;
    cursor: pointer;
    color: var(--text-muted);
    font-size: 0.75rem;
    font-family: var(--font-sans);
    padding: 0;
    transition: color var(--transition-fast);
  }

  .ep-back:hover {
    color: var(--text-primary);
  }

  .ep-entity-header {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .ep-entity-name {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .ep-entity-desc {
    font-size: 0.82rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: var(--line-height-normal);
  }

  .ep-sub-panels {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .ep-sub-panel {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius);
  }
</style>
