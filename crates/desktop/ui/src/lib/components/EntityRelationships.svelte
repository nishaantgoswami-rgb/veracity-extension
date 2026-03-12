<script lang="ts">
  import { getEntityRelationships } from '../api';
  import type { EntityLink, EvidenceLifecycleState } from '../types/kg';

  interface Props {
    entityId: string;
    onSelectEntity?: (entityId: string) => void;
    onClose?: () => void;
  }

  let { entityId, onSelectEntity, onClose }: Props = $props();

  let links: EntityLink[] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);

  $effect(() => {
    loading = true;
    error = null;
    links = [];
    getEntityRelationships(entityId)
      .then(data => { links = data; })
      .catch(e => { error = e instanceof Error ? e.message : 'Failed to load relationships.'; })
      .finally(() => { loading = false; });
  });

  function lifecycleColor(state: EvidenceLifecycleState): string {
    switch (state) {
      case 'active': return 'var(--lifecycle-active)';
      case 'superseded': return 'var(--lifecycle-superseded)';
      case 'recontextualized': return 'var(--lifecycle-recontextualized)';
      default: return 'var(--lifecycle-retracted)';
    }
  }

  function formatLinkType(t: string): string {
    return t.replace(/-/g, ' ');
  }
</script>

<div class="er-panel">
  <div class="er-header">
    <span class="er-title">Relationships</span>
    {#if onClose}
      <button class="er-close" onclick={onClose} aria-label="Close">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M18 6L6 18M6 6l12 12"/>
        </svg>
      </button>
    {/if}
  </div>

  {#if loading}
    <div class="er-loading">
      <div class="spinner"></div>
    </div>
  {:else if error}
    <p class="er-error">{error}</p>
  {:else if links.length === 0}
    <p class="er-empty">No relationships found for this entity.</p>
  {:else}
    <ul class="er-list">
      {#each links as link (link.link_id)}
        <li class="er-item">
          <span class="er-link-type">{formatLinkType(link.link_type)}</span>
          <button
            class="er-entity-name"
            onclick={() => onSelectEntity?.(link.related_entity.entity_id)}
          >
            {link.related_entity.name}
          </button>
          <span
            class="er-badge"
            style="color: {lifecycleColor(link.related_entity.lifecycle_state)}; border-color: {lifecycleColor(link.related_entity.lifecycle_state)}"
          >
            {link.related_entity.lifecycle_state}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .er-panel {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .er-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 8px 6px;
  }

  .er-title {
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .er-close {
    background: none;
    border: none;
    cursor: pointer;
    color: var(--text-muted);
    padding: 2px;
    display: flex;
    align-items: center;
    border-radius: var(--border-radius-sm);
    transition: color var(--transition-fast);
  }

  .er-close:hover {
    color: var(--text-primary);
  }

  .er-loading {
    display: flex;
    justify-content: center;
    padding: 16px;
  }

  .spinner {
    width: 20px;
    height: 20px;
    border: 2px solid var(--glass-border);
    border-top-color: var(--accent-primary);
    border-radius: 50%;
    animation: spin 0.7s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .er-error {
    padding: 8px;
    font-size: 0.78rem;
    color: var(--accent-danger);
  }

  .er-empty {
    padding: 8px;
    font-size: 0.78rem;
    color: var(--text-muted);
  }

  .er-list {
    list-style: none;
    overflow-y: auto;
  }

  .er-item {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 8px;
    border-top: 1px solid var(--glass-border);
    flex-wrap: wrap;
  }

  .er-link-type {
    font-size: 0.68rem;
    color: var(--text-muted);
    text-transform: lowercase;
    flex-shrink: 0;
  }

  .er-entity-name {
    background: none;
    border: none;
    cursor: pointer;
    color: var(--accent-primary);
    font-size: 0.82rem;
    font-family: var(--font-sans);
    padding: 0;
    text-decoration: underline;
    text-underline-offset: 2px;
    flex: 1;
    text-align: left;
    transition: color var(--transition-fast);
  }

  .er-entity-name:hover {
    color: var(--accent-primary-hover);
  }

  .er-badge {
    font-size: 0.62rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: var(--border-radius-sm);
    border: 1px solid currentColor;
    flex-shrink: 0;
  }
</style>
