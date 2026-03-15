# Task 3: Sidebar Redesign -- Inquiries / Research / Investigations

## Overview

Replace the flat thread/inquiry list sidebar with a three-section navigation panel. The sidebar becomes the primary navigation hub for all three modes. Reference: Claude's sidebar (clean, minimal, grouped sections).

## Dependencies

- Task 1 (rename to inquiries) must be complete.
- Task 4 (workspace data model) is NOT required -- Research and Investigations sections show placeholder content until workspaces exist.

## Layout

```
+----------------------------------+
| VERACITY                         |
+----------------------------------+
| [+ New inquiry]    [Search] [Gear]|
+----------------------------------+
|                                  |
| INQUIRIES                        |
|   Today                          |
|     What is the latest on...     |
|     Did senator X really say...  |
|   Yesterday                      |
|     Climate report claims...     |
|   Previous 7 days                |
|     ...                          |
|                                  |
| RESEARCH                         |
|   Your research workspaces       |
|   will show up here              |
|                                  |
| INVESTIGATIONS                   |
|   Your investigations will       |
|   show up here                   |
|                                  |
+----------------------------------+
```

## Files to Create/Modify

### 1. Replace sidebar component

**Delete:** `crates/desktop/ui/src/lib/components/investigation/InquirySidebar.svelte` (after task 1)
**Create:** `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte`

This is a full replacement, not a modification of the old sidebar.

### 2. Component structure

```svelte
<script lang="ts">
  import { inquiryStore } from '../../stores/inquiries.svelte';
  // workspaceStore will be imported once task 4 is complete
  // import { workspaceStore } from '../../stores/workspaces.svelte';
  import type { Inquiry } from '../../types/inquiry';

  let {
    selectedId,
    onSelect,
    onNewInquiry,
    onSearch,
    onSettings,
  }: {
    selectedId: string | null;
    onSelect: (id: string, type: 'inquiry' | 'research' | 'investigation') => void;
    onNewInquiry: () => void;
    onSearch?: () => void;
    onSettings?: () => void;
  } = $props();

  // Group inquiries by time period
  let groupedInquiries = $derived(groupByTime(inquiryStore.inquiries));

  // Collapsible sections
  let inquiriesExpanded = $state(true);
  let researchExpanded = $state(true);
  let investigationsExpanded = $state(true);

  // Placeholder data until task 4 provides workspaces
  let researchWorkspaces = $derived([]); // will be: workspaceStore.workspaces.filter(w => w.type === 'research')
  let investigationWorkspaces = $derived([]); // will be: workspaceStore.workspaces.filter(w => w.type === 'investigation')
</script>
```

### 3. Time grouping function

```typescript
interface GroupedInquiries {
  label: string;
  items: Inquiry[];
}

function groupByTime(inquiries: Inquiry[]): GroupedInquiries[] {
  const now = Date.now();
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
```

### 4. Template structure

```svelte
<nav class="sidebar">
  <!-- Header -->
  <div class="sidebar-header">
    <span class="sidebar-logo">Veracity</span>
  </div>

  <!-- Actions bar -->
  <div class="sidebar-actions">
    <button class="action-btn action-btn--primary" onclick={onNewInquiry}>
      <svg><!-- plus icon --></svg>
      New inquiry
    </button>
    <button class="action-btn action-btn--icon" onclick={onSearch} title="Search">
      <svg><!-- search icon --></svg>
    </button>
    <button class="action-btn action-btn--icon" onclick={onSettings} title="Settings">
      <svg><!-- gear icon --></svg>
    </button>
  </div>

  <!-- Scrollable content -->
  <div class="sidebar-content">

    <!-- INQUIRIES section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => inquiriesExpanded = !inquiriesExpanded}>
        <span class="section-title">Inquiries</span>
        <svg class="section-chevron" class:rotated={!inquiriesExpanded}><!-- chevron --></svg>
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
                >
                  <span class="nav-item-title">{inquiry.title}</span>
                </button>
              {/each}
            </div>
          {/each}
        {/if}
      {/if}
    </section>

    <!-- RESEARCH section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => researchExpanded = !researchExpanded}>
        <span class="section-title">Research</span>
        <svg class="section-chevron" class:rotated={!researchExpanded}><!-- chevron --></svg>
      </button>
      {#if researchExpanded}
        {#if researchWorkspaces.length === 0}
          <p class="section-empty">Your research workspaces will show up here</p>
        {:else}
          {#each researchWorkspaces as ws}
            <button
              class="nav-item"
              class:selected={selectedId === ws.id}
              onclick={() => onSelect(ws.id, 'research')}
            >
              <span class="nav-item-title">{ws.title}</span>
              <span class="nav-item-meta">{ws.knowledgeGraph.claims.length} claims</span>
            </button>
          {/each}
        {/if}
      {/if}
    </section>

    <!-- INVESTIGATIONS section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => investigationsExpanded = !investigationsExpanded}>
        <span class="section-title">Investigations</span>
        <svg class="section-chevron" class:rotated={!investigationsExpanded}><!-- chevron --></svg>
      </button>
      {#if investigationsExpanded}
        {#if investigationWorkspaces.length === 0}
          <p class="section-empty">Your investigations will show up here</p>
        {:else}
          {#each investigationWorkspaces as ws}
            <button
              class="nav-item"
              class:selected={selectedId === ws.id}
              onclick={() => onSelect(ws.id, 'investigation')}
            >
              <span class="nav-item-status" class:active={ws.researcherEngineStatus === 'active'} class:paused={ws.researcherEngineStatus === 'paused'} class:complete={ws.researcherEngineStatus === 'complete'}></span>
              <span class="nav-item-title">{ws.title}</span>
            </button>
          {/each}
        {/if}
      {/if}
    </section>

  </div>
</nav>
```

### 5. CSS Styling

Follow the existing dark theme. Key variables from the codebase:

```css
.sidebar {
  display: flex;
  flex-direction: column;
  width: 260px;
  height: 100%;
  background: var(--bg-secondary);
  border-right: 1px solid var(--glass-border);
  overflow: hidden;
}

.sidebar-header {
  padding: 16px 16px 8px;
  border-bottom: 1px solid var(--glass-border);
}

.sidebar-logo {
  font-size: 15px;
  font-weight: 700;
  color: var(--text-primary);
  letter-spacing: -0.01em;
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

.section-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  width: 100%;
  padding: 8px 16px;
  background: none;
  border: none;
  cursor: pointer;
  color: var(--text-muted);
}

.section-header:hover {
  color: var(--text-secondary);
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

.nav-item-meta {
  font-size: 11px;
  color: var(--text-muted);
  white-space: nowrap;
}

/* Investigation status indicators */
.nav-item-status {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex-shrink: 0;
}

.nav-item-status.active {
  background: var(--accent-success);
  box-shadow: 0 0 4px var(--accent-success);
  animation: pulse 2s ease-in-out infinite;
}

.nav-item-status.paused {
  background: var(--accent-warning);
}

.nav-item-status.complete {
  background: var(--text-muted);
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}
```

### 6. Update InvestigationWorkspace.svelte

**File:** `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

Replace the old sidebar import and usage:

```svelte
<!-- Old -->
<InquirySidebar ... />

<!-- New -->
<Sidebar
  {selectedId}
  onSelect={handleSelect}
  onNewInquiry={handleNewInquiry}
  onSearch={handleSearch}
  onSettings={handleSettings}
/>
```

Add navigation state management:

```typescript
let selectedId = $state<string | null>(null);
let selectedType = $state<'inquiry' | 'research' | 'investigation'>('inquiry');

function handleSelect(id: string, type: 'inquiry' | 'research' | 'investigation') {
  selectedId = id;
  selectedType = type;
}

function handleNewInquiry() {
  const id = inquiryStore.createInquiry();
  selectedId = id;
  selectedType = 'inquiry';
}
```

The main content area uses `selectedType` to decide what to render:

```svelte
{#if selectedType === 'inquiry'}
  <InquiryView inquiryId={selectedId} ... />
{:else if selectedType === 'research'}
  <!-- Placeholder: "Research workspace view coming soon" -->
  <div class="placeholder">Research workspace view (Task 5)</div>
{:else if selectedType === 'investigation'}
  <!-- Placeholder: "Investigation workspace view coming soon" -->
  <div class="placeholder">Investigation workspace view (Task 6)</div>
{/if}
```

### 7. Delete old sidebar

After the new sidebar is working, delete:
- `crates/desktop/ui/src/lib/components/investigation/InquirySidebar.svelte`

## Context menu (stretch)

Each nav item should support right-click or hover menu with:
- Rename
- Delete
- (For inquiries) Link to workspace

This can be deferred to a follow-up task if needed.

## Important Notes

- The sidebar is purely navigational. It does not change what the main content area renders -- it only passes the selected ID and type up to the parent.
- Research and Investigation sections will show placeholders until tasks 4-6 provide real workspace data. The sidebar should be designed to accept workspace data once available.
- Maintain the existing 260px sidebar width (or whatever the current sidebar uses).
- Keep the scrollbar styling minimal (thin, dark track) to match the existing theme.
- The `onSearch` callback is for a future global search feature -- wire it up as a no-op or show a "Coming soon" toast.

## Acceptance Criteria

1. Three-section sidebar renders with Inquiries, Research, and Investigations sections
2. Inquiries section shows existing inquiry sessions grouped by time (Today, Yesterday, Previous 7 days, etc.)
3. Research section shows placeholder text ("Your research workspaces will show up here")
4. Investigations section shows placeholder text ("Your investigations will show up here")
5. Clicking an inquiry in sidebar selects it and the main content area shows the inquiry chat
6. New inquiry button creates a new inquiry session and selects it
7. Sections are collapsible
8. Selected item is visually highlighted with accent border
9. Investigation items (when they exist) show status indicator (green dot for active, yellow for paused, gray for complete)
10. Styling matches existing dark theme (uses `var(--bg-secondary)`, `var(--text-primary)`, etc.)
11. Build passes
