<script lang="ts">
  import { getEntityLifecycle } from '../api';
  import type { LifecycleTransition, EvidenceLifecycleState } from '../types/kg';

  interface Props {
    entityId: string;
    currentState: EvidenceLifecycleState;
  }

  let { entityId, currentState }: Props = $props();

  let transitions: LifecycleTransition[] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);

  $effect(() => {
    loading = true;
    error = null;
    transitions = [];
    getEntityLifecycle(entityId)
      .then(data => { transitions = data; })
      .catch(e => { error = e instanceof Error ? e.message : 'Failed to load timeline.'; })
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

  function transitionColor(type: LifecycleTransition['transition_type']): string {
    switch (type) {
      case 'supersession': return 'var(--lifecycle-superseded)';
      case 'recontextualization': return 'var(--lifecycle-recontextualized)';
      default: return 'var(--lifecycle-retracted)';
    }
  }

  function formatDate(iso: string): string {
    try {
      return new Date(iso).toLocaleDateString(undefined, {
        year: 'numeric', month: 'short', day: 'numeric',
      });
    } catch {
      return iso;
    }
  }

  function formatTransitionType(t: LifecycleTransition['transition_type']): string {
    const map: Record<LifecycleTransition['transition_type'], string> = {
      supersession: 'Superseded',
      negation: 'Negated',
      retraction: 'Retracted',
      'fabrication-marker': 'Marked Fabricated',
      recontextualization: 'Recontextualized',
    };
    return map[t] ?? t;
  }
</script>

<div class="et-panel">
  <div class="et-header">
    <span class="et-title">Lifecycle History</span>
    <span
      class="et-current-badge"
      style="color: {lifecycleColor(currentState)}; border-color: {lifecycleColor(currentState)}"
    >
      {currentState}
    </span>
  </div>

  {#if loading}
    <div class="et-loading">
      <div class="spinner"></div>
    </div>
  {:else if error}
    <p class="et-error">{error}</p>
  {:else if transitions.length === 0}
    <p class="et-empty">No lifecycle changes recorded.</p>
  {:else}
    <div class="et-timeline">
      {#each transitions as t (t.transitioned_at + t.transition_type)}
        <div class="et-entry">
          <div class="et-dot" style="background: {transitionColor(t.transition_type)}"></div>
          <div class="et-content">
            <span class="et-type">{formatTransitionType(t.transition_type)}</span>
            <span class="et-date">{formatDate(t.transitioned_at)}</span>
            {#if t.transition_reason}
              <p class="et-reason">{t.transition_reason}</p>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .et-panel {
    display: flex;
    flex-direction: column;
  }

  .et-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 8px 6px;
  }

  .et-title {
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .et-current-badge {
    font-size: 0.62rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: var(--border-radius-sm);
    border: 1px solid currentColor;
  }

  .et-loading {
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

  .et-error {
    padding: 8px;
    font-size: 0.78rem;
    color: var(--accent-danger);
  }

  .et-empty {
    padding: 8px;
    font-size: 0.78rem;
    color: var(--text-muted);
  }

  .et-timeline {
    position: relative;
    padding: 4px 8px 8px 24px;
    border-left: 2px solid var(--glass-border);
    margin-left: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .et-entry {
    position: relative;
  }

  .et-dot {
    position: absolute;
    left: -29px;
    top: 4px;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .et-content {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .et-type {
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .et-date {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .et-reason {
    font-size: 0.75rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: var(--line-height-normal);
  }
</style>
