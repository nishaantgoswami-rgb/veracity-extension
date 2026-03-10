<script lang="ts">
  import { onMount } from 'svelte';
  import type { Subscription, Topic, SourceType } from '../types';
  import { getSourceTypeLabel } from '../types';
  import AccountDropdown from './AccountDropdown.svelte';

  interface Props {
    subscriptions: Subscription[];
    topics: Topic[];
    selectedId: string | null;
    collapsed?: boolean;
    currentView?: 'feed' | 'research' | 'library' | 'workspace_detail' | 'sources' | 'discover' | 'exports' | 'settings' | 'monitor';
    onSelect: (id: string) => void;
    onUnsubscribe: (id: string) => void;
    onUnfollowTopic: (id: string) => void;
    onShowLogin: () => void;
    onShowSettings: () => void;
    monitorUpdateCount?: number;
    onToggleCollapse?: () => void;
    onSwitchView?: (view: 'feed' | 'research' | 'library' | 'workspace_detail' | 'sources' | 'discover' | 'exports' | 'settings' | 'monitor') => void;
  }

  let { subscriptions, topics, selectedId, collapsed = false, currentView = 'feed', monitorUpdateCount = 0, onSelect, onUnsubscribe, onUnfollowTopic, onShowLogin, onShowSettings, onToggleCollapse, onSwitchView }: Props = $props();

  // Track window width for responsive auto-collapse
  let windowWidth = $state(typeof window !== 'undefined' ? window.innerWidth : 1200);
  const NARROW_BREAKPOINT = 900;
  
  // Effectively collapsed when manually collapsed OR window is narrow
  let isEffectivelyCollapsed = $derived(collapsed || windowWidth < NARROW_BREAKPOINT);

  onMount(() => {
    const handleResize = () => {
      windowWidth = window.innerWidth;
    };
    window.addEventListener('resize', handleResize);
    return () => window.removeEventListener('resize', handleResize);
  });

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

<aside class="sidebar" class:collapsed={isEffectivelyCollapsed}>
  <header class="sidebar-header">
    <AccountDropdown onShowLogin={onShowLogin} onShowSettings={onShowSettings} collapsed={isEffectivelyCollapsed} />
  </header>

  <!-- View Switcher -->
  {#if !isEffectivelyCollapsed}
    <div class="view-switcher">
      <button 
        class="view-btn" 
        class:active={currentView === 'feed'}
        onclick={() => onSwitchView?.('feed')}
        title="Live Monitor"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M4 11a9 9 0 0 1 9 9"/>
          <path d="M4 4a16 16 0 0 1 16 16"/>
          <circle cx="5" cy="19" r="1"/>
        </svg>
        <span>Monitor</span>
      </button>
      <button 
        class="view-btn" 
        class:active={currentView === 'research'}
        onclick={() => onSwitchView?.('research')}
        title="Research Workbench"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="11" cy="11" r="8"/>
          <path d="m21 21-4.3-4.3"/>
        </svg>
        <span>Workbench</span>
      </button>
      <button 
        class="view-btn" 
        class:active={currentView === 'library'}
        onclick={() => onSwitchView?.('library')}
        title="Case Library"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/>
        </svg>
        <span>Casefiles</span>
        {#if monitorUpdateCount > 0}
          <span class="monitor-badge">{monitorUpdateCount}</span>
        {/if}
      </button>
      <button
        class="view-btn"
        class:active={currentView === 'monitor'}
        onclick={() => onSwitchView?.('monitor')}
        title="Monitor Updates"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="12" cy="12" r="10"/>
          <path d="M12 6v6l4 2"/>
        </svg>
        <span>Updates</span>
        {#if monitorUpdateCount > 0}
          <span class="monitor-badge">{monitorUpdateCount}</span>
        {/if}
      </button>
      <button
        class="view-btn"
        class:active={currentView === 'sources'}
        onclick={() => onSwitchView?.('sources')}
        title="Sourcebook"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/>
          <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>
        </svg>
        <span>Sourcebook</span>
      </button>
      <button 
        class="view-btn" 
        class:active={currentView === 'discover'}
        onclick={() => onSwitchView?.('discover')}
        title="Scout New Sources"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <circle cx="12" cy="12" r="10"/>
          <path d="M12 16v-4M12 8h.01"/>
        </svg>
        <span>Scout</span>
      </button>
      <button 
        class="view-btn" 
        class:active={currentView === 'exports'}
        onclick={() => onSwitchView?.('exports')}
        title="Export Archive"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
          <polyline points="7 10 12 15 17 10"/>
          <line x1="12" y1="15" x2="12" y2="3"/>
        </svg>
        <span>Archive</span>
      </button>
    </div>
  {:else}
    <div class="collapsed-views">
      <button
        class="nav-item"
        class:active={currentView === 'feed'}
        onclick={() => onSwitchView?.('feed')}
        aria-label="Monitor"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <path d="M4 11a9 9 0 0 1 9 9"/>
          <path d="M4 4a16 16 0 0 1 16 16"/>
          <circle cx="5" cy="19" r="1"/>
        </svg>
      </button>
      <button
        class="nav-item"
        class:active={currentView === 'research'}
        onclick={() => onSwitchView?.('research')}
        aria-label="Workbench"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <circle cx="11" cy="11" r="8"/>
          <path d="m21 21-4.3-4.3"/>
        </svg>
      </button>
      <button
        class="nav-item"
        class:active={currentView === 'library'}
        onclick={() => onSwitchView?.('library')}
        aria-label="Casefiles"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/>
        </svg>
      </button>
      <button
        class="nav-item"
        class:active={currentView === 'monitor'}
        onclick={() => onSwitchView?.('monitor')}
        aria-label="Updates"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <circle cx="12" cy="12" r="10"/>
          <path d="M12 6v6l4 2"/>
        </svg>
      </button>
      <button
        class="nav-item"
        class:active={currentView === 'sources'}
        onclick={() => onSwitchView?.('sources')}
        aria-label="Sourcebook"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/>
          <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>
        </svg>
      </button>
      <button
        class="nav-item"
        class:active={currentView === 'discover'}
        onclick={() => onSwitchView?.('discover')}
        aria-label="Scout"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <circle cx="12" cy="12" r="10"/>
          <path d="M12 16v-4M12 8h.01"/>
        </svg>
      </button>
      <button
        class="nav-item"
        class:active={currentView === 'exports'}
        onclick={() => onSwitchView?.('exports')}
        aria-label="Archive"
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
          <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/>
          <polyline points="7 10 12 15 17 10"/>
          <line x1="12" y1="15" x2="12" y2="3"/>
        </svg>
      </button>
    </div>
  {/if}

  <nav class="sidebar-nav">
    {#if !isEffectivelyCollapsed}
      {#if topics.length > 0 || subscriptions.length > 0}
        <div class="nav-divider"></div>
      {/if}

      <!-- Topics Section -->
        {#if topics.length > 0}
          <section class="feed-group topics-group">
          <h2 class="group-title">Tracked Questions</h2>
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
                  aria-label={`Unfollow topic ${topic.name}`}
                  title="Unfollow topic"
                  onclick={() => onUnfollowTopic(topic.id)}
                >
                  <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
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
                    aria-label={`Unsubscribe from ${sub.name}`}
                    title="Unsubscribe"
                    onclick={() => onUnsubscribe(sub.id)}
                  >
                    <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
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
          <div class="empty-icon">
            <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
              <path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/>
              <path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/>
            </svg>
          </div>
          <p class="empty-text">No sources in rotation</p>
          <p class="empty-hint">Use Scout to add the first source to your research desk</p>
        </div>
      {/if}
    {/if}
    </nav>

    <footer class="sidebar-footer">
      <button class="collapse-toggle" class:expanded={!isEffectivelyCollapsed} aria-label={isEffectivelyCollapsed ? "Expand sidebar" : "Collapse sidebar"} aria-expanded={!isEffectivelyCollapsed} onclick={onToggleCollapse} title={isEffectivelyCollapsed ? "Expand sidebar (Ctrl+B)" : "Collapse sidebar (Ctrl+B)"}>
        {#if isEffectivelyCollapsed}
          <!-- Expand icon (chevron right with bar) -->
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M4 4h2v16H4V4zm6.293 3.293a1 1 0 0 1 1.414 0l5 5a1 1 0 0 1 0 1.414l-5 5a1 1 0 0 1-1.414-1.414L14.586 13H9a1 1 0 1 1 0-2h5.586l-4.293-4.293a1 1 0 0 1 0-1.414z"/>
          </svg>
        {:else}
          <!-- Collapse icon (chevron left with bar) -->
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
            <path d="M18 4h2v16h-2V4zm-4.293 3.293a1 1 0 0 1 0 1.414L9.414 13H15a1 1 0 1 1 0 2H9.414l4.293 4.293a1 1 0 0 1-1.414 1.414l-5-5a1 1 0 0 1 0-1.414l5-5a1 1 0 0 1 1.414 0z"/>
          </svg>
          <span>Collapse</span>
        {/if}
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
    background: #141414;
    border-right: 1px solid #2d2d2d;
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
    padding: 0 10px;
    height: 56px;
    border-bottom: 1px solid #2d2d2d;
    gap: var(--spacing-xs);
  }

  .sidebar.collapsed .sidebar-header {
    justify-content: center;
    padding: 0;
  }

  .view-switcher {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
    padding: 10px;
    border-bottom: 1px solid var(--glass-border);
  }

  .view-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    padding: 8px 10px;
    border: none;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.03);
    color: var(--text-secondary);
    font-size: 0.76rem;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .view-btn:hover {
    background: var(--bg-secondary);
    color: var(--text-primary);
  }

  .view-btn.active {
    background: var(--accent-primary);
    color: white;
  }

  .monitor-badge {
    margin-left: auto;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 9px;
    background: #dc2626;
    color: white;
    font-size: 0.65rem;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    line-height: 1;
  }

  .collapsed-views {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 8px;
    border-bottom: 1px solid var(--glass-border);
  }

  .collapsed-views .nav-item {
    width: 36px;
    height: 36px;
    padding: 0;
    justify-content: center;
  }

  .collapsed-views .nav-item.active {
    background: var(--accent-primary);
    color: white;
  }

  .collapse-toggle {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-xs);
    width: 36px;
    height: 36px;
    background: rgba(88, 166, 255, 0.1);
    border: 1px solid rgba(88, 166, 255, 0.3);
    border-radius: 8px;
    color: var(--accent-primary);
    cursor: pointer;
    transition: all 0.15s ease;
    flex-shrink: 0;
    font-size: var(--font-size-sm);
  }

  .collapse-toggle.expanded {
    width: 100%;
    padding: 0 12px;
  }

  .collapse-toggle svg {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
  }

  .collapse-toggle:hover {
    background: rgba(88, 166, 255, 0.2);
    color: var(--accent-primary);
    border-color: rgba(88, 166, 255, 0.5);
  }

  .sidebar-footer {
    height: 52px;
    padding: 0 12px;
    border-top: 1px solid rgba(48, 54, 61, 0.6);
    display: flex;
    align-items: center;
    justify-content: flex-start;
    flex-shrink: 0;
  }

  .sidebar.collapsed .sidebar-footer {
    padding: 0 var(--spacing-md);
    justify-content: center;
  }

  .sidebar-nav {
    flex: 1;
    overflow-y: auto;
    padding: 8px 0;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    width: 100%;
    padding: 10px 12px;
    background: transparent;
    border-radius: var(--border-radius);
    color: var(--text-secondary);
    font-size: 0.92rem;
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
    margin: 10px 12px;
  }

  .feed-group {
    margin-bottom: var(--spacing-md);
  }

  .group-title {
    padding: 8px 12px;
    font-size: 0.72rem;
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
    padding: 9px 12px;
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
    font-size: 0.92rem;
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

  .empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: var(--spacing-lg);
    text-align: center;
  }

  .empty-icon {
    color: #484f58;
    margin-bottom: var(--spacing-sm);
  }

  .empty-text {
    font-size: var(--font-size-md, 14px);
    color: var(--text-secondary);
    margin: 0 0 var(--spacing-xs) 0;
  }

  .empty-hint {
    font-size: var(--font-size-sm, 12px);
    color: var(--text-muted);
    margin: 0;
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

</style>
