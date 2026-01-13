<script lang="ts">
  import type { Subscription, SourceType } from '../types';
  import { getSourceTypeLabel } from '../types';

  interface Props {
    subscriptions: Subscription[];
    selectedId: string | null;
    onSelect: (id: string) => void;
    onAddFeed: () => void;
    onRefresh: () => void;
    onUnsubscribe: (id: string) => void;
    isLoading: boolean;
  }

  let { subscriptions, selectedId, onSelect, onAddFeed, onRefresh, onUnsubscribe, isLoading }: Props = $props();

  // Group subscriptions by source type
  let groupedSubscriptions = $derived.by(() => {
    const groups: Record<SourceType, Subscription[]> = {
      independent: [],
      msm: [],
      substack: [],
      government: [],
      other: [],
    };

    for (const sub of subscriptions) {
      const type = sub.source_type as SourceType;
      if (type in groups) {
        groups[type].push(sub);
      } else {
        groups.other.push(sub);
      }
    }

    return groups;
  });

  function formatDate(dateStr: string | null): string {
    if (!dateStr) return 'Never';
    const date = new Date(dateStr);
    return date.toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  }
</script>

<aside class="sidebar">
  <header class="sidebar-header">
    <h1 class="logo">VERACITY</h1>
    <button class="icon-btn" onclick={onRefresh} disabled={isLoading} title="Refresh all feeds">
      {#if isLoading}
        <span class="spinner"></span>
      {:else}
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
          <path
            d="M8 3a5 5 0 1 0 4.546 2.914.5.5 0 0 1 .908-.417A6 6 0 1 1 8 2v1z"
          />
          <path
            d="M8 4.466V.534a.25.25 0 0 1 .41-.192l2.36 1.966c.12.1.12.284 0 .384L8.41 4.658A.25.25 0 0 1 8 4.466z"
          />
        </svg>
      {/if}
    </button>
  </header>

  <nav class="sidebar-nav">
    {#each Object.entries(groupedSubscriptions) as [type, subs]}
      {#if subs.length > 0}
        <section class="feed-group">
          <h2 class="group-title">{getSourceTypeLabel(type as SourceType)}</h2>
          <ul class="feed-list">
            {#each subs as sub (sub.id)}
              <li
                class="feed-item"
                class:selected={selectedId === sub.id}
                class:inactive={!sub.is_active}
              >
                <button
                  class="feed-btn"
                  onclick={() => onSelect(sub.id)}
                >
                  <span class="feed-name">{sub.name}</span>
                  <span class="feed-meta">{formatDate(sub.last_fetched)}</span>
                </button>
                <button
                  class="unsubscribe-btn"
                  title="Unsubscribe"
                  onclick={() => onUnsubscribe(sub.id)}
                >
                  <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor">
                    <path d="M4.646 4.646a.5.5 0 0 1 .708 0L8 7.293l2.646-2.647a.5.5 0 0 1 .708.708L8.707 8l2.647 2.646a.5.5 0 0 1-.708.708L8 8.707l-2.646 2.647a.5.5 0 0 1-.708-.708L7.293 8 4.646 5.354a.5.5 0 0 1 0-.708z"/>
                  </svg>
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
    {/each}

    {#if subscriptions.length === 0}
      <div class="empty-state">
        <p class="text-secondary">No subscriptions yet</p>
      </div>
    {/if}
  </nav>

  <footer class="sidebar-footer">
    <button class="add-feed-btn" onclick={onAddFeed}>
      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
        <path d="M8 2a.5.5 0 0 1 .5.5v5h5a.5.5 0 0 1 0 1h-5v5a.5.5 0 0 1-1 0v-5h-5a.5.5 0 0 1 0-1h5v-5A.5.5 0 0 1 8 2z" />
      </svg>
      Add Feed
    </button>
  </footer>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-width);
    height: 100%;
    display: flex;
    flex-direction: column;
    background-color: var(--bg-secondary);
    border-right: 1px solid var(--border-color);
  }

  .sidebar-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--spacing-md);
    border-bottom: 1px solid var(--border-color);
  }

  .logo {
    font-size: var(--font-size-lg);
    font-weight: 700;
    letter-spacing: 0.1em;
    color: var(--accent-primary);
  }

  .icon-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    padding: 0;
    background: transparent;
    color: var(--text-secondary);
  }

  .icon-btn:hover {
    color: var(--text-primary);
    background-color: var(--bg-hover);
  }

  .sidebar-nav {
    flex: 1;
    overflow-y: auto;
    padding: var(--spacing-sm) 0;
  }

  .feed-group {
    margin-bottom: var(--spacing-md);
  }

  .group-title {
    padding: var(--spacing-sm) var(--spacing-md);
    font-size: var(--font-size-xs);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
  }

  .feed-list {
    list-style: none;
  }

  .feed-item {
    display: flex;
    align-items: center;
    width: 100%;
    color: var(--text-secondary);
  }

  .feed-item:hover {
    background-color: var(--bg-hover);
    color: var(--text-primary);
  }

  .feed-item.selected {
    background-color: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .feed-item.inactive {
    opacity: 0.5;
  }

  .feed-btn {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex: 1;
    padding: var(--spacing-sm) var(--spacing-md);
    background: transparent;
    border-radius: 0;
    text-align: left;
    color: inherit;
  }

  .feed-name {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .feed-meta {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    margin-left: var(--spacing-sm);
  }

  .unsubscribe-btn {
    display: none;
    align-items: center;
    justify-content: center;
    padding: var(--spacing-xs);
    margin-right: var(--spacing-sm);
    background: transparent;
    color: var(--text-muted);
  }

  .feed-item:hover .unsubscribe-btn {
    display: flex;
  }

  .unsubscribe-btn:hover {
    color: var(--error);
  }

  .sidebar-footer {
    padding: var(--spacing-md);
    border-top: 1px solid var(--border-color);
  }

  .add-feed-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-sm);
    width: 100%;
    padding: var(--spacing-sm) var(--spacing-md);
  }

  .empty-state {
    padding: var(--spacing-lg);
  }
</style>
