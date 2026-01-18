<script lang="ts">
  import type { Subscription, Topic, SourceType } from '../types';
  import { getSourceTypeLabel } from '../types';
  import AccountDropdown from './AccountDropdown.svelte';

  type ViewType = 'today' | 'search';

  interface Props {
    subscriptions: Subscription[];
    topics: Topic[];
    selectedId: string | null;
    currentView: ViewType;
    collapsed?: boolean;
    onSelect: (id: string) => void;
    onViewChange: (view: ViewType) => void;
    onAddFeed: () => void;
    onUnsubscribe: (id: string) => void;
    onUnfollowTopic: (id: string) => void;
    onShowLogin: () => void;
    onShowSettings: () => void;
    onToggleCollapse?: () => void;
  }

  let { subscriptions, topics, selectedId, currentView, collapsed = false, onSelect, onViewChange, onAddFeed, onUnsubscribe, onUnfollowTopic, onShowLogin, onShowSettings, onToggleCollapse }: Props = $props();

  // Extract short name from full feed title
  function getShortName(name: string): string {
    // Remove common suffixes like "- News", "| Latest", etc.
    const cleaned = name
      .replace(/\s*[-|:]\s*(Latest|News|Updates|Feed|RSS|Blog|Home|Headlines).*$/i, '')
      .replace(/\s*».*$/, '')
      .trim();
    return cleaned || name;
  }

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

</script>

<aside class="sidebar" class:collapsed>
  <header class="sidebar-header">
    {#if collapsed}
      <button class="collapse-toggle" onclick={onToggleCollapse} title="Expand sidebar">
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
          <path d="M4 8a.5.5 0 0 1 .5-.5h5.793L8.146 5.354a.5.5 0 1 1 .708-.708l3 3a.5.5 0 0 1 0 .708l-3 3a.5.5 0 0 1-.708-.708L10.293 8.5H4.5A.5.5 0 0 1 4 8z"/>
        </svg>
      </button>
    {:else}
      <AccountDropdown onShowLogin={onShowLogin} onShowSettings={onShowSettings} />
      <button class="collapse-toggle" onclick={onToggleCollapse} title="Collapse sidebar">
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
          <path d="M12 8a.5.5 0 0 1-.5.5H5.707l2.147 2.146a.5.5 0 0 1-.708.708l-3-3a.5.5 0 0 1 0-.708l3-3a.5.5 0 1 1 .708.708L5.707 7.5H11.5a.5.5 0 0 1 .5.5z"/>
        </svg>
      </button>
    {/if}
  </header>

  <nav class="sidebar-nav">
    <!-- Primary Navigation -->
    <section class="nav-primary">
      <button 
        class="nav-item" 
        class:active={currentView === 'today' && !selectedId}
        onclick={() => onViewChange('today')}
        title="Today"
      >
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
          <path d="M4 .5a.5.5 0 0 0-1 0V1H2a2 2 0 0 0-2 2v1h16V3a2 2 0 0 0-2-2h-1V.5a.5.5 0 0 0-1 0V1H4V.5zM16 14V5H0v9a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2z"/>
        </svg>
        {#if !collapsed}<span>Today</span>{/if}
      </button>
      <button 
        class="nav-item" 
        class:active={currentView === 'search'}
        onclick={() => onViewChange('search')}
        title="Search"
      >
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
          <path d="M11.742 10.344a6.5 6.5 0 1 0-1.397 1.398h-.001c.03.04.062.078.098.115l3.85 3.85a1 1 0 0 0 1.415-1.414l-3.85-3.85a1.007 1.007 0 0 0-.115-.1zM12 6.5a5.5 5.5 0 1 1-11 0 5.5 5.5 0 0 1 11 0z"/>
        </svg>
        {#if !collapsed}<span>Search</span>{/if}
      </button>
    </section>

    {#if !collapsed}
      <div class="nav-divider"></div>

      <!-- Topics Section -->
      {#if topics.length > 0}
        <section class="feed-group topics-group">
          <h2 class="group-title">Topics</h2>
          <ul class="feed-list">
            {#each topics as topic (topic.id)}
              <li class="feed-item topic-item">
                <button
                  class="feed-btn topic-btn"
                  title={topic.description || topic.name}
                >
                  <svg class="topic-icon" width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                    <path d="M6 10.5a.5.5 0 0 1 .5-.5h3a.5.5 0 0 1 0 1h-3a.5.5 0 0 1-.5-.5zm-2-3a.5.5 0 0 1 .5-.5h7a.5.5 0 0 1 0 1h-7a.5.5 0 0 1-.5-.5zm-2-3a.5.5 0 0 1 .5-.5h11a.5.5 0 0 1 0 1h-11a.5.5 0 0 1-.5-.5z"/>
                  </svg>
                  <span class="feed-name">{topic.name}</span>
                </button>
                <button
                  class="unsubscribe-btn"
                  title="Unfollow topic"
                  onclick={() => onUnfollowTopic(topic.id)}
                >
                  <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor">
                    <path d="M4.646 4.646a.5.5 0 0 1 .708 0L8 7.293l2.646-2.647a.5.5 0 0 1 .708.708L8.707 8l2.647 2.646a.5.5 0 0 1-.708.708L8 8.707l-2.646 2.647a.5.5 0 0 1-.708-.708L7.293 8 4.646 5.354a.5.5 0 0 1 0-.708z"/>
                  </svg>
                </button>
              </li>
            {/each}
          </ul>
        </section>
        
        <div class="nav-divider"></div>
      {/if}

      <!-- Feeds Section -->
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
                    title={sub.name}
                  >
                    <span class="feed-name">{getShortName(sub.name)}</span>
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
    {/if}
    </nav>

    <footer class="sidebar-footer">
      <button class="add-feed-btn" onclick={onAddFeed} title="Add Feed">
        <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
          <path d="M8 2a.5.5 0 0 1 .5.5v5h5a.5.5 0 0 1 0 1h-5v5a.5.5 0 0 1-1 0v-5h-5a.5.5 0 0 1 0-1h5v-5A.5.5 0 0 1 8 2z" />
        </svg>
        {#if !collapsed}Add Feed{/if}
      </button>
    </footer>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-width);
    min-width: var(--sidebar-width);
    height: 100%;
    display: flex;
    flex-direction: column;
    background: #0d1117;
    border-right: 1px solid rgba(48, 54, 61, 0.6);
    flex-shrink: 0;
    transition: width 0.2s ease, min-width 0.2s ease;
  }

  .sidebar.collapsed {
    width: var(--sidebar-collapsed-width);
    min-width: var(--sidebar-collapsed-width);
  }

  .sidebar-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 var(--spacing-sm);
    height: 48px;
    border-bottom: 1px solid rgba(48, 54, 61, 0.6);
    gap: var(--spacing-xs);
  }

  .sidebar.collapsed .sidebar-header {
    justify-content: center;
    padding: 0;
  }

  .collapse-toggle {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    background: transparent;
    border: none;
    border-radius: var(--border-radius);
    color: var(--text-tertiary);
    cursor: pointer;
    transition: all 0.15s ease;
    flex-shrink: 0;
  }

  .collapse-toggle:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .sidebar-nav {
    flex: 1;
    overflow-y: auto;
    padding: var(--spacing-sm) 0;
  }

  /* Primary Navigation (Today, Search) */
  .nav-primary {
    padding: 0 var(--spacing-sm);
    margin-bottom: var(--spacing-sm);
  }

  .sidebar.collapsed .nav-primary {
    padding: 0 4px;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    width: 100%;
    padding: var(--spacing-sm) var(--spacing-md);
    background: transparent;
    border-radius: var(--border-radius);
    color: var(--text-secondary);
    font-size: var(--font-size-sm);
    text-align: left;
    transition: all 0.15s ease;
  }

  .sidebar.collapsed .nav-item {
    justify-content: center;
    padding: var(--spacing-sm);
  }

  .nav-item:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .nav-item.active {
    background: linear-gradient(90deg, rgba(88, 166, 255, 0.18) 0%, rgba(88, 166, 255, 0.05) 100%);
    color: var(--accent-primary);
  }

  .nav-item svg {
    flex-shrink: 0;
    opacity: 0.7;
  }

  .nav-item.active svg {
    opacity: 1;
  }

  .nav-divider {
    height: 1px;
    background: rgba(48, 54, 61, 0.6);
    margin: var(--spacing-sm) var(--spacing-md);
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
    background: linear-gradient(90deg, rgba(88, 166, 255, 0.18) 0%, rgba(88, 166, 255, 0.05) 100%);
    border-left: 2px solid var(--accent-primary);
    color: var(--text-primary);
    box-shadow: inset 0 0 20px rgba(88, 166, 255, 0.08);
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
    border-top: 1px solid rgba(48, 54, 61, 0.6);
  }

  .sidebar.collapsed .sidebar-footer {
    padding: var(--spacing-sm);
  }

  .add-feed-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-sm);
    width: 100%;
    padding: var(--spacing-sm) var(--spacing-md);
    background: linear-gradient(135deg, rgba(88, 166, 255, 0.08) 0%, rgba(88, 166, 255, 0.03) 100%);
    border: 1px solid rgba(88, 166, 255, 0.2);
    transition: all 0.2s ease;
  }

  .sidebar.collapsed .add-feed-btn {
    padding: var(--spacing-sm);
    width: 32px;
    height: 32px;
  }

  .add-feed-btn:hover {
    background: linear-gradient(135deg, rgba(88, 166, 255, 0.15) 0%, rgba(88, 166, 255, 0.08) 100%);
    border-color: rgba(88, 166, 255, 0.4);
    box-shadow: 0 0 20px rgba(88, 166, 255, 0.2), inset 0 0 20px rgba(88, 166, 255, 0.05);
  }

  .empty-state {
    padding: var(--spacing-lg);
  }

  /* Topics styling */
  .topics-group {
    margin-bottom: var(--spacing-sm);
  }

  .topic-item {
    color: var(--text-secondary);
  }

  .topic-item:hover {
    background-color: var(--bg-hover);
    color: var(--text-primary);
  }

  .topic-btn {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
  }

  .topic-icon {
    flex-shrink: 0;
    opacity: 0.6;
    color: #a371f7;
  }

  .topic-item:hover .topic-icon {
    opacity: 1;
  }

  /* ============================================
     RESPONSIVE DESIGN - CSS Media Queries
     ============================================ */

  /* Medium screens - narrower sidebar */
  @media (max-width: 1100px) {
    .sidebar {
      width: 180px;
      min-width: 180px;
    }
  }

  /* Small screens - icons only */
  @media (max-width: 900px) {
    .sidebar {
      width: var(--sidebar-collapsed-width);
      min-width: var(--sidebar-collapsed-width);
    }

    .sidebar-header {
      justify-content: center;
      padding: 0;
    }

    /* Hide account dropdown, show only toggle */
    .sidebar-header :global(.account-dropdown) {
      display: none;
    }

    .collapse-toggle {
      display: none;
    }

    .nav-primary {
      padding: 0 4px;
    }

    .nav-item {
      justify-content: center;
      padding: var(--spacing-sm);
    }

    .nav-item span {
      display: none;
    }

    /* Hide feed lists and groups on small screens */
    .nav-divider,
    .feed-group,
    .topics-group,
    .empty-state {
      display: none;
    }

    .sidebar-footer {
      padding: var(--spacing-sm);
    }

    .add-feed-btn {
      width: 32px;
      height: 32px;
      padding: var(--spacing-sm);
    }
  }

  /* Very small screens - hide sidebar completely */
  @media (max-width: 600px) {
    .sidebar {
      display: none;
    }
  }
</style>
