<script lang="ts">
  import { inquiryStore } from '../../stores/inquiries.svelte';
  import { focusStore } from '../../stores/focuses.svelte';
  import LifecycleStatusBadge from '../focus/LifecycleStatusBadge.svelte';
  import type { Inquiry } from '../../types/inquiry';
  import type { FocusType } from '../../types/focus';

  type AppView = 'feed' | 'research' | 'library' | 'workspace_detail' | 'sources' | 'discover' | 'exports' | 'settings' | 'monitor';
  
  let {
    selectedId,
    onSelect,
    onNewInquiry,
    onNewFocus,
    onSearch,
    onSettings,
    onDeleteInquiry,
    onDeleteFocus,
    onSwitchView,
  }: {
    selectedId: string | null;
    onSelect: (id: string, type: 'inquiry' | 'research' | 'investigation') => void;
    onNewInquiry: () => void;
    onNewFocus?: (type: FocusType) => void;
    onSearch?: () => void;
    onSettings?: () => void;
    onDeleteInquiry?: (id: string) => void;
    onDeleteFocus?: (id: string) => void;
    onSwitchView?: (view: AppView) => void;
  } = $props();

  let showNavMenu = $state(false);

  const CONTEXT_MENU_WIDTH = 180;
  const CONTEXT_MENU_HEIGHT = 48;
  const CONTEXT_MENU_GUTTER = 8;

  // Context menu state
  let contextMenu: { x: number; y: number; itemId: string; itemType: 'inquiry' | 'focus' } | null = $state(null);

  function clamp(value: number, min: number, max: number): number {
    return Math.min(Math.max(value, min), max);
  }

  function handleContextMenu(e: MouseEvent, itemId: string, itemType: 'inquiry' | 'focus' = 'inquiry') {
    e.preventDefault();

    const target = e.currentTarget as HTMLElement;
    const targetRect = target.getBoundingClientRect();

    const x = clamp(
      e.clientX - CONTEXT_MENU_WIDTH / 2,
      targetRect.left + CONTEXT_MENU_GUTTER,
      targetRect.right - CONTEXT_MENU_WIDTH - CONTEXT_MENU_GUTTER,
    );
    const y = clamp(
      e.clientY - 12,
      CONTEXT_MENU_GUTTER,
      window.innerHeight - CONTEXT_MENU_HEIGHT - CONTEXT_MENU_GUTTER,
    );

    contextMenu = { x, y, itemId, itemType };
  }

  function handleDeleteItem() {
    if (!contextMenu) return;
    if (contextMenu.itemType === 'inquiry') {
      onDeleteInquiry?.(contextMenu.itemId);
    } else {
      onDeleteFocus?.(contextMenu.itemId);
    }
    contextMenu = null;
  }

  function closeContextMenu() {
    contextMenu = null;
  }

  // Group inquiries by time period — exclude inquiries linked to a focus
  let standaloneInquiries = $derived(inquiryStore.inquiries.filter(i => !i.workspaceId && !i.focusId));
  let groupedInquiries = $derived(groupByTime(standaloneInquiries));

  // Collapsible sections
  let inquiriesExpanded = $state(true);
  let researchExpanded = $state(true);
  let investigationsExpanded = $state(true);

  // Get focuses from the store
  let researchFocuses = $derived(focusStore.focuses.filter(f => f.type === 'research'));
  let investigationFocuses = $derived(focusStore.focuses.filter(f => f.type === 'investigation'));

  interface GroupedInquiries {
    label: string;
    items: Inquiry[];
  }

  function groupByTime(inquiries: Inquiry[]): GroupedInquiries[] {
    const dayMs = 86_400_000;
    const today = new Date(); today.setHours(0, 0, 0, 0);
    const todayMs = today.getTime();
    const yesterdayMs = todayMs - dayMs;
    const weekMs = todayMs - 7 * dayMs;
    const monthMs = todayMs - 30 * dayMs;

    const groups: GroupedInquiries[] = [];
    const sorted = [...inquiries].sort((a, b) => b.updatedAt - a.updatedAt);

    const todayItems = sorted.filter(i => i.updatedAt >= todayMs);
    const yesterdayItems = sorted.filter(i => i.updatedAt >= yesterdayMs && i.updatedAt < todayMs);
    const weekItems = sorted.filter(i => i.updatedAt >= weekMs && i.updatedAt < yesterdayMs);
    const monthItems = sorted.filter(i => i.updatedAt >= monthMs && i.updatedAt < weekMs);
    const olderItems = sorted.filter(i => i.updatedAt < monthMs);

    if (todayItems.length) groups.push({ label: 'Today', items: todayItems });
    if (yesterdayItems.length) groups.push({ label: 'Yesterday', items: yesterdayItems });
    if (weekItems.length) groups.push({ label: 'Previous 7 days', items: weekItems });
    if (monthItems.length) groups.push({ label: 'Previous 30 days', items: monthItems });
    if (olderItems.length) groups.push({ label: 'Older', items: olderItems });

    return groups;
  }

  // Get the focus type for display in linked badge
  function getFocusType(focusId: string): FocusType | undefined {
    const focus = focusStore.get(focusId);
    return focus?.type;
  }
</script>

<nav class="sidebar">
  <!-- Header with nav menu -->
  <div class="sidebar-header">
    {#if onSwitchView}
      <div class="nav-menu-anchor">
        <button class="nav-menu-trigger" onclick={() => showNavMenu = !showNavMenu} title="Navigate">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M3 12h18M3 6h18M3 18h18"/></svg>
        </button>
        {#if showNavMenu}
          <button class="nav-menu-backdrop" type="button" aria-label="Close navigation menu" onclick={() => showNavMenu = false}></button>
          <div class="nav-menu-dropdown">
            <button class="nav-menu-item" onclick={() => { onSwitchView('feed'); showNavMenu = false; }}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 11a9 9 0 0 1 9 9"/><path d="M4 4a16 16 0 0 1 16 16"/><circle cx="5" cy="19" r="1"/></svg>
              Monitor
            </button>
            <button class="nav-menu-item nav-menu-item--active" disabled>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/></svg>
              Workbench
            </button>
            <button class="nav-menu-item" onclick={() => { onSwitchView('library'); showNavMenu = false; }}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/></svg>
              Workspaces
            </button>
            <button class="nav-menu-item" onclick={() => { onSwitchView('settings'); showNavMenu = false; }}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06A1.65 1.65 0 0 0 4.6 15"/></svg>
              Settings
            </button>
          </div>
        {/if}
      </div>
    {/if}
    <span class="sidebar-logo">Veracity</span>
  </div>

  <!-- Actions bar -->
  <div class="sidebar-actions">
    <button class="action-btn action-btn--primary" onclick={onNewInquiry}>
      <svg width="14" height="14" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg">
        <path d="M8 2v12M2 8h12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
      </svg>
      New inquiry
    </button>
    <button class="action-btn action-btn--icon" onclick={onSearch} title="Search">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">
        <circle cx="11" cy="11" r="8" stroke="currentColor" stroke-width="2"/>
        <path d="m21 21-4.3-4.3" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
      </svg>
    </button>
    <button class="action-btn action-btn--icon" onclick={onSettings} title="Settings">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" xmlns="http://www.w3.org/2000/svg">
        <circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="2"/>
        <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z" stroke="currentColor" stroke-width="2"/>
      </svg>
    </button>
  </div>

  <!-- Scrollable content -->
  <div class="sidebar-content">

    <!-- INQUIRIES section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => inquiriesExpanded = !inquiriesExpanded}>
        <span class="section-title">Inquiries</span>
        <svg class="section-chevron" class:rotated={!inquiriesExpanded} width="12" height="12" viewBox="0 0 12 12" fill="currentColor">
          <path d="M4 2l4 4-4 4V2z"/>
        </svg>
      </button>
      {#if inquiriesExpanded}
        {#if groupedInquiries.length === 0}
          <p class="section-empty">Your inquiries will show up here</p>
        {:else}
          {#each groupedInquiries as group}
            <div class="time-group">
              <span class="time-label">{group.label}</span>
              {#each group.items as inquiry}
                <button
                  class="nav-item"
                  class:selected={selectedId === inquiry.id}
                  onclick={() => onSelect(inquiry.id, 'inquiry')}
                  oncontextmenu={(e) => handleContextMenu(e, inquiry.id, 'inquiry')}
                >
                  <span class="nav-item-title">{inquiry.title}</span>
                  {#if inquiry.workspaceId}
                    <span
                      class="nav-item-linked"
                      class:linked-research={getFocusType(inquiry.workspaceId) === 'research'}
                      class:linked-investigation={getFocusType(inquiry.workspaceId) === 'investigation'}
                      title="Linked to focus"
                    >
                      {getFocusType(inquiry.workspaceId) === 'research' ? 'R' : 'I'}
                    </span>
                  {/if}
                </button>
              {/each}
            </div>
          {/each}
        {/if}
      {/if}
    </section>

    <!-- RESEARCH section -->
    <section class="sidebar-section">
      <div class="section-header-row">
        <button class="section-header" onclick={() => researchExpanded = !researchExpanded}>
          <span class="section-title">Research</span>
          <svg class="section-chevron" class:rotated={!researchExpanded} width="12" height="12" viewBox="0 0 12 12" fill="currentColor">
            <path d="M4 2l4 4-4 4V2z"/>
          </svg>
        </button>
        <button class="section-add-btn" onclick={() => onNewFocus?.('research')} title="New research focus">
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
            <path d="M8 2v12M2 8h12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
          </svg>
        </button>
      </div>
      {#if researchExpanded}
        {#if researchFocuses.length === 0}
          <p class="section-empty">Your research focuses will show up here</p>
        {:else}
          {#each researchFocuses as focus}
            <button
              class="nav-item"
              class:selected={selectedId === focus.id}
              onclick={() => onSelect(focus.id, 'research')}
              oncontextmenu={(e) => handleContextMenu(e, focus.id, 'focus')}
            >
              <span class="nav-item-title">{focus.title}</span>
            </button>
          {/each}
        {/if}
      {/if}
    </section>

    <!-- INVESTIGATIONS section -->
    <section class="sidebar-section">
      <div class="section-header-row">
        <button class="section-header" onclick={() => investigationsExpanded = !investigationsExpanded}>
          <span class="section-title">Investigations</span>
          <svg class="section-chevron" class:rotated={!investigationsExpanded} width="12" height="12" viewBox="0 0 12 12" fill="currentColor">
            <path d="M4 2l4 4-4 4V2z"/>
          </svg>
        </button>
        <button class="section-add-btn" onclick={() => onNewFocus?.('investigation')} title="New investigation focus">
          <svg width="12" height="12" viewBox="0 0 16 16" fill="none">
            <path d="M8 2v12M2 8h12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
          </svg>
        </button>
      </div>
      {#if investigationsExpanded}
        {#if investigationFocuses.length === 0}
          <p class="section-empty">Your investigations will show up here</p>
        {:else}
          {#each investigationFocuses as focus}
            <button
              class="nav-item"
              class:selected={selectedId === focus.id}
              onclick={() => onSelect(focus.id, 'investigation')}
              oncontextmenu={(e) => handleContextMenu(e, focus.id, 'focus')}
            >
              <span class="nav-item-title">{focus.title}</span>
              <span class="nav-item-badge">
                <LifecycleStatusBadge
                  status={
                    focus.engine_status === 'active' ? 'active'
                    : focus.engine_status === 'complete' ? 'concluded'
                    : 'dormant'
                  }
                />
              </span>
            </button>
          {/each}
        {/if}
      {/if}
    </section>

  </div>
</nav>

<!-- Context menu -->
{#if contextMenu}
  <button class="ctx-backdrop" type="button" aria-label="Close context menu" onclick={closeContextMenu}></button>
  <div class="ctx-menu" style="left: {contextMenu.x}px; top: {contextMenu.y}px;">
    <button class="ctx-item ctx-item--danger" onclick={handleDeleteItem}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
      Delete
    </button>
  </div>
{/if}

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    width: 260px;
    height: 100%;
    background: var(--bg-primary);
    border-right: 1px solid var(--glass-border);
    overflow: hidden;
  }

  .sidebar-header {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px;
    border-bottom: 1px solid var(--glass-border);
    height: 44px;
  }

  .sidebar-logo {
    font-size: 14px;
    font-weight: 700;
    color: var(--text-primary);
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  /* ── Nav menu ── */
  .nav-menu-anchor {
    position: relative;
  }

  .nav-menu-trigger {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: background 0.12s, color 0.12s;
  }

  .nav-menu-trigger:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .nav-menu-backdrop {
    position: fixed;
    inset: 0;
    z-index: 99;
    padding: 0;
    margin: 0;
    border: none;
    background: transparent;
    appearance: none;
  }

  .nav-menu-dropdown {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 100;
    min-width: 160px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    padding: 4px;
    box-shadow: var(--shadow-md);
  }

  .nav-menu-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 7px 10px;
    background: none;
    border: none;
    border-radius: 5px;
    font-size: 12px;
    color: var(--text-secondary);
    cursor: pointer;
    transition: background 0.1s;
  }

  .nav-menu-item:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .nav-menu-item--active {
    color: var(--accent-primary);
    font-weight: 600;
    cursor: default;
  }

  .sidebar-actions {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 12px;
  }

  .action-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border: none;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
    transition: background 0.15s ease;
  }

  .action-btn--primary {
    flex: 1;
    background: var(--bg-hover);
    color: var(--text-primary);
    border: 1px solid var(--glass-border);
  }

  .action-btn--primary:hover {
    background: var(--bg-tertiary);
    border-color: var(--accent-primary);
  }

  .action-btn--icon {
    background: transparent;
    color: var(--text-muted);
    padding: 6px;
  }

  .action-btn--icon:hover {
    color: var(--accent-primary);
    background: var(--bg-hover);
  }

  .sidebar-content {
    flex: 1;
    overflow-y: auto;
    padding: 4px 0;
  }

  .sidebar-section {
    margin-bottom: 4px;
  }

  .section-header-row {
    display: flex;
    align-items: center;
    padding-right: 8px;
  }

  .section-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex: 1;
    padding: 8px 16px;
    background: none;
    border: none;
    cursor: pointer;
    color: var(--text-muted);
  }

  .section-header:hover {
    color: var(--text-secondary);
  }

  .section-add-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 22px;
    height: 22px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    flex-shrink: 0;
    opacity: 0;
    transition: opacity 0.12s, background 0.12s, color 0.12s;
  }

  .section-header-row:hover .section-add-btn {
    opacity: 1;
  }

  .section-add-btn:hover {
    background: var(--bg-hover);
    color: var(--accent-primary);
  }

  .section-title {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .section-chevron {
    width: 12px;
    height: 12px;
    transition: transform 0.15s ease;
  }

  .section-chevron.rotated {
    transform: rotate(-90deg);
  }

  .section-empty {
    padding: 8px 16px;
    font-size: 12px;
    color: var(--text-muted);
    font-style: italic;
  }

  .time-group {
    margin-bottom: 2px;
  }

  .time-label {
    display: block;
    padding: 4px 16px;
    font-size: 11px;
    color: var(--text-muted);
    font-weight: 500;
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 16px;
    background: none;
    border: none;
    cursor: pointer;
    text-align: left;
    border-radius: 0;
    transition: background 0.1s ease;
  }

  .nav-item:hover {
    background: var(--bg-hover);
  }

  .nav-item.selected {
    background: var(--bg-tertiary);
    border-left: 2px solid var(--accent-primary);
  }

  .nav-item-title {
    font-size: 13px;
    color: var(--text-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    flex: 1;
  }

  .nav-item-linked {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    border-radius: 3px;
    font-size: 9px;
    font-weight: 700;
    flex-shrink: 0;
  }

  .nav-item-linked.linked-research {
    background: color-mix(in srgb, var(--accent-primary) 20%, transparent);
    color: var(--accent-primary);
  }

  .nav-item-linked.linked-investigation {
    background: color-mix(in srgb, var(--accent-warning) 20%, transparent);
    color: var(--accent-warning);
  }

  /* Investigation lifecycle badge in sidebar */
  .nav-item-badge {
    flex-shrink: 0;
    margin-left: auto;
    /* Scale down LifecycleStatusBadge for compact sidebar display */
    transform: scale(0.75);
    transform-origin: right center;
  }

  /* Context menu */
  .ctx-backdrop {
    position: fixed;
    inset: 0;
    z-index: 999;
    padding: 0;
    margin: 0;
    border: none;
    background: transparent;
    appearance: none;
  }

  .ctx-menu {
    position: fixed;
    z-index: 1000;
    min-width: 140px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    padding: 4px;
    box-shadow: var(--shadow-md);
  }

  .ctx-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 8px 12px;
    background: none;
    border: none;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
    color: var(--text-secondary);
    transition: background 0.1s ease;
  }

  .ctx-item:hover {
    background: var(--bg-hover);
  }

  .ctx-item--danger {
    color: var(--accent-danger);
  }

  .ctx-item--danger:hover {
    background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
  }
</style>
