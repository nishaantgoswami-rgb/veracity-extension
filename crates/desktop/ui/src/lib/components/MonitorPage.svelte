<script lang="ts">
  import { onMount } from 'svelte';
  import {
    getWorkspaces,
    getMonitorUpdates,
    acknowledgeUpdate,
    acknowledgeAllUpdates,
  } from '../api';
  import { showError, showSuccess } from '../stores/notifications';
  import type { MonitorUpdate, Workspace } from '../types';

  interface Props {
    onNavigateToWorkspace?: (workspaceId: string) => void;
  }

  let { onNavigateToWorkspace }: Props = $props();

  // State
  let loading = $state(true);
  let workspaces: Workspace[] = $state([]);
  let updatesByWorkspace: Map<string, MonitorUpdate[]> = $state(new Map());
  let refreshTimer: ReturnType<typeof setInterval> | undefined = $state(undefined);

  // Derived: workspace name lookup
  let workspaceNames = $derived(
    new Map(workspaces.map(w => [w.id, w.name]))
  );

  // Derived: workspaces that have unacknowledged updates, sorted by most recent update
  let workspaceGroups = $derived.by(() => {
    const groups: Array<{ workspaceId: string; name: string; updates: MonitorUpdate[] }> = [];
    for (const [wsId, updates] of updatesByWorkspace) {
      if (updates.length > 0) {
        groups.push({
          workspaceId: wsId,
          name: workspaceNames.get(wsId) ?? 'Unknown Workspace',
          updates: updates.sort(
            (a, b) => new Date(b.detected_at).getTime() - new Date(a.detected_at).getTime()
          ),
        });
      }
    }
    // Sort groups by most recent update
    groups.sort((a, b) => {
      const aTime = a.updates[0] ? new Date(a.updates[0].detected_at).getTime() : 0;
      const bTime = b.updates[0] ? new Date(b.updates[0].detected_at).getTime() : 0;
      return bTime - aTime;
    });
    return groups;
  });

  let totalUpdateCount = $derived(
    workspaceGroups.reduce((sum, g) => sum + g.updates.length, 0)
  );

  async function loadData() {
    try {
      workspaces = await getWorkspaces();
      const newMap = new Map<string, MonitorUpdate[]>();
      const results = await Promise.allSettled(
        workspaces.map(async (ws) => {
          const updates = await getMonitorUpdates(ws.id, false);
          return { id: ws.id, updates };
        })
      );
      for (const result of results) {
        if (result.status === 'fulfilled' && result.value.updates.length > 0) {
          newMap.set(result.value.id, result.value.updates);
        }
      }
      updatesByWorkspace = newMap;
    } catch (e) {
      console.error('Failed to load monitor data:', e);
      showError('Failed to load monitor updates.');
    } finally {
      loading = false;
    }
  }

  async function handleAcknowledge(updateId: string, workspaceId: string) {
    try {
      await acknowledgeUpdate(updateId);
      // Remove from local state
      const current = updatesByWorkspace.get(workspaceId);
      if (current) {
        const filtered = current.filter(u => u.id !== updateId);
        const newMap = new Map(updatesByWorkspace);
        if (filtered.length > 0) {
          newMap.set(workspaceId, filtered);
        } else {
          newMap.delete(workspaceId);
        }
        updatesByWorkspace = newMap;
      }
    } catch (e) {
      showError('Failed to acknowledge update.');
    }
  }

  async function handleAcknowledgeAll(workspaceId: string) {
    try {
      await acknowledgeAllUpdates(workspaceId);
      const newMap = new Map(updatesByWorkspace);
      newMap.delete(workspaceId);
      updatesByWorkspace = newMap;
      showSuccess('All updates acknowledged');
    } catch (e) {
      showError('Failed to acknowledge updates.');
    }
  }

  function formatRelativeTime(dateStr: string): string {
    const now = Date.now();
    const then = new Date(dateStr).getTime();
    const diffMs = now - then;
    const diffSec = Math.floor(diffMs / 1000);
    const diffMin = Math.floor(diffSec / 60);
    const diffHr = Math.floor(diffMin / 60);
    const diffDay = Math.floor(diffHr / 24);

    if (diffSec < 60) return 'just now';
    if (diffMin < 60) return `${diffMin} minute${diffMin === 1 ? '' : 's'} ago`;
    if (diffHr < 24) return `${diffHr} hour${diffHr === 1 ? '' : 's'} ago`;
    if (diffDay < 30) return `${diffDay} day${diffDay === 1 ? '' : 's'} ago`;
    // Fall back to absolute date
    return new Date(dateStr).toLocaleDateString('en-US', {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
    });
  }

  onMount(() => {
    loadData();
    refreshTimer = setInterval(loadData, 60_000);
    return () => {
      if (refreshTimer) clearInterval(refreshTimer);
    };
  });
</script>

<div class="monitor-page">
  <header class="page-header">
    <div class="header-left">
      <h1>Monitor Dashboard</h1>
      <p class="subtitle">Unacknowledged updates across all monitored casefiles</p>
    </div>
    {#if totalUpdateCount > 0}
      <div class="header-right">
        <span class="total-badge">{totalUpdateCount} update{totalUpdateCount === 1 ? '' : 's'}</span>
      </div>
    {/if}
  </header>

  {#if loading}
    <div class="loading-state">
      <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" class="spin">
        <path d="M12 2v4M12 18v4M4.93 4.93l2.83 2.83M16.24 16.24l2.83 2.83M2 12h4M18 12h4M4.93 19.07l2.83-2.83M16.24 7.76l2.83-2.83"/>
      </svg>
      <p>Loading monitor updates...</p>
    </div>
  {:else if workspaceGroups.length === 0}
    <div class="empty-state">
      <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <circle cx="12" cy="12" r="10"/>
        <path d="M12 6v6l4 2"/>
      </svg>
      <h3>No new updates</h3>
      <p>Your monitored casefiles are quiet.</p>
    </div>
  {:else}
    <div class="workspace-groups">
      {#each workspaceGroups as group (group.workspaceId)}
        <section class="workspace-group">
          <div class="group-header">
            <button
              class="workspace-name-btn"
              onclick={() => onNavigateToWorkspace?.(group.workspaceId)}
              title="Open casefile"
            >
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/>
              </svg>
              <span>{group.name}</span>
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" class="chevron">
                <path d="M9 18l6-6-6-6"/>
              </svg>
            </button>
            <div class="group-actions">
              <span class="group-count">{group.updates.length} update{group.updates.length === 1 ? '' : 's'}</span>
              <button class="ack-all-btn" onclick={() => handleAcknowledgeAll(group.workspaceId)}>
                Acknowledge All
              </button>
            </div>
          </div>

          <div class="update-list">
            {#each group.updates as update (update.id)}
              <div class="update-item">
                <div class="update-content">
                  <div class="update-top">
                    <a href={update.source_url} target="_blank" rel="noopener noreferrer" class="update-source">
                      {update.title || update.source_url}
                    </a>
                    <span class="update-time">{formatRelativeTime(update.detected_at)}</span>
                  </div>
                  {#if update.summary}
                    <p class="update-summary">{update.summary}</p>
                  {/if}
                  {#if update.title && update.source_url}
                    <span class="update-url">{update.source_url}</span>
                  {/if}
                </div>
                <button
                  class="ack-btn"
                  onclick={() => handleAcknowledge(update.id, group.workspaceId)}
                  title="Acknowledge"
                >
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M20 6L9 17l-5-5"/>
                  </svg>
                </button>
              </div>
            {/each}
          </div>
        </section>
      {/each}
    </div>
  {/if}
</div>

<style>
  .monitor-page {
    padding: 24px;
    height: 100%;
    overflow-y: auto;
    max-width: 960px;
    margin: 0 auto;
  }

  .page-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    margin-bottom: 32px;
    gap: 24px;
    flex-wrap: wrap;
  }

  .header-left h1 {
    font-size: 1.5rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 4px 0;
  }

  .subtitle {
    font-size: 0.875rem;
    color: var(--text-tertiary);
    margin: 0;
  }

  .header-right {
    display: flex;
    align-items: center;
  }

  .total-badge {
    font-size: 0.8rem;
    font-weight: 600;
    padding: 5px 14px;
    border-radius: 999px;
    background: var(--alert-danger-bg);
    color: var(--accent-danger);
  }

  /* Loading */
  .loading-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 200px;
    color: var(--text-tertiary);
    gap: 12px;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }
  .spin {
    animation: spin 1.2s linear infinite;
  }

  /* Empty */
  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 64px 24px;
    text-align: center;
    color: var(--text-tertiary);
  }

  .empty-state svg {
    margin-bottom: 16px;
    opacity: 0.4;
  }

  .empty-state h3 {
    font-size: 1.125rem;
    color: var(--text-secondary);
    margin: 0 0 8px 0;
  }

  .empty-state p {
    font-size: 0.875rem;
    margin: 0;
  }

  /* Groups */
  .workspace-groups {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .workspace-group {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    overflow: hidden;
  }

  .group-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 20px;
    border-bottom: 1px solid var(--glass-border);
    gap: 12px;
    flex-wrap: wrap;
  }

  .workspace-name-btn {
    display: flex;
    align-items: center;
    gap: 8px;
    background: none;
    border: none;
    color: var(--text-primary);
    font-size: 0.95rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
    transition: color 0.15s;
  }

  .workspace-name-btn:hover {
    color: var(--accent-primary);
  }

  .workspace-name-btn .chevron {
    opacity: 0;
    transition: opacity 0.15s;
  }

  .workspace-name-btn:hover .chevron {
    opacity: 1;
  }

  .group-actions {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .group-count {
    font-size: 0.75rem;
    color: var(--text-tertiary);
  }

  .ack-all-btn {
    padding: 6px 12px;
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    font-size: 0.75rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
  }

  .ack-all-btn:hover {
    background: var(--bg-secondary);
    color: var(--text-primary);
    border-color: var(--accent-primary);
  }

  /* Update list */
  .update-list {
    display: flex;
    flex-direction: column;
  }

  .update-item {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 20px;
    border-bottom: 1px solid var(--glass-border);
    border-left: 3px solid var(--accent-primary);
    transition: background 0.1s;
  }

  .update-item:last-child {
    border-bottom: none;
  }

  .update-item:hover {
    background: var(--glass-glow);
  }

  .update-content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .update-top {
    display: flex;
    align-items: baseline;
    gap: 12px;
    flex-wrap: wrap;
  }

  .update-source {
    font-size: 0.85rem;
    color: var(--accent-primary);
    text-decoration: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .update-source:hover {
    text-decoration: underline;
  }

  .update-time {
    font-size: 0.7rem;
    color: var(--text-tertiary);
    white-space: nowrap;
    flex-shrink: 0;
  }

  .update-summary {
    font-size: 0.8rem;
    color: var(--text-secondary);
    margin: 0;
    line-height: 1.5;
  }

  .update-url {
    font-size: 0.7rem;
    color: var(--text-tertiary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .ack-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    background: transparent;
    color: var(--text-tertiary);
    cursor: pointer;
    flex-shrink: 0;
    transition: all 0.15s;
    margin-top: 2px;
  }

  .ack-btn:hover {
    background: color-mix(in srgb, var(--accent-success) 10%, transparent);
    border-color: var(--accent-success);
    color: var(--accent-success);
  }
</style>
