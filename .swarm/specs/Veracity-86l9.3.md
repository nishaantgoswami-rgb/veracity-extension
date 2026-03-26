# 86l9.3 — Build InquiryThreadBar component

## Overview

Horizontal bar at the bottom of the Focus view showing linked inquiry tabs. Clicking a tab opens a drawer that slides up from the bottom, showing the full `InquiryView` for that inquiry. The graph remains visible above the drawer.

## Target File

Create `crates/desktop/ui/src/lib/components/focus/InquiryThreadBar.svelte`

## Reference

- Read `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte` — the component that renders inside the drawer when an inquiry tab is clicked
- Read `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` — for how `InquiryView` is currently used with its props

## What To Do

### Exact Component

```svelte
<script lang="ts">
  // ── Props ──
  interface Props {
    inquiries: { id: string; title: string; nodeCount: number }[];
    activeInquiryId: string | null;
    onSelectInquiry: (id: string) => void;
    onNewInquiry: () => void;
    isDrawerOpen: boolean;
  }

  let { inquiries, activeInquiryId, onSelectInquiry, onNewInquiry, isDrawerOpen }: Props = $props();

  // ── Handlers ──
  function handleTabClick(id: string) {
    if (activeInquiryId === id && isDrawerOpen) {
      // Clicking the active tab again should close the drawer — parent handles this
      // We just re-emit the same ID; parent decides to toggle
    }
    onSelectInquiry(id);
  }

  function truncate(text: string, max: number): string {
    return text.length > max ? text.slice(0, max - 1) + '\u2026' : text;
  }
</script>

<div class="itb" class:drawer-open={isDrawerOpen}>
  <!-- Collapse handle (visible when drawer is open) -->
  {#if isDrawerOpen}
    <div class="itb-handle">
      <button
        class="itb-handle-btn"
        onclick={() => onSelectInquiry(activeInquiryId ?? '')}
        title="Collapse inquiry drawer"
      >
        <svg width="24" height="4" viewBox="0 0 24 4">
          <rect x="0" y="0" width="24" height="4" rx="2" fill="var(--text-muted)" />
        </svg>
      </button>
    </div>
  {/if}

  <!-- Tab bar -->
  <div class="itb-tabs">
    <div class="itb-tab-scroll">
      {#each inquiries as inquiry}
        <button
          class="itb-tab"
          class:active={activeInquiryId === inquiry.id}
          onclick={() => handleTabClick(inquiry.id)}
          title={inquiry.title}
        >
          <span class="itb-tab-title">{truncate(inquiry.title, 28)}</span>
          {#if inquiry.nodeCount > 0}
            <span class="itb-tab-badge">{inquiry.nodeCount}</span>
          {/if}
        </button>
      {/each}

      <button class="itb-new" onclick={onNewInquiry} title="Start new inquiry">
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
          <path d="M8 2v12M2 8h12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
        </svg>
        New Inquiry
      </button>
    </div>
  </div>
</div>

<style>
  .itb {
    display: flex;
    flex-direction: column;
    background: var(--bg-secondary);
    border-top: 1px solid var(--glass-border);
    flex-shrink: 0;
  }

  /* ── Collapse handle ── */
  .itb-handle {
    display: flex;
    justify-content: center;
    padding: 4px 0;
    border-bottom: 1px solid var(--glass-border);
  }

  .itb-handle-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 4px 16px;
    border: none;
    background: transparent;
    cursor: pointer;
    border-radius: 4px;
    transition: background 0.12s;
  }

  .itb-handle-btn:hover {
    background: var(--bg-hover);
  }

  /* ── Tab bar ── */
  .itb-tabs {
    padding: 8px 16px;
    height: 48px;
    display: flex;
    align-items: center;
  }

  .itb-tab-scroll {
    display: flex;
    gap: 6px;
    overflow-x: auto;
    scrollbar-width: none;
    -ms-overflow-style: none;
    flex: 1;
    align-items: center;
  }

  .itb-tab-scroll::-webkit-scrollbar {
    display: none;
  }

  .itb-tab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-primary);
    color: var(--text-secondary);
    font-size: 0.8rem;
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
    transition: all 0.15s;
  }

  .itb-tab:hover {
    border-color: var(--glass-border-hover);
    color: var(--text-primary);
  }

  .itb-tab.active {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    background: rgba(122, 184, 230, 0.08);
  }

  .itb-tab-title {
    max-width: 180px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .itb-tab-badge {
    font-size: 0.6rem;
    font-weight: 700;
    min-width: 18px;
    height: 18px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 9px;
    background: rgba(122, 184, 230, 0.12);
    color: var(--accent-primary);
  }

  .itb-new {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 6px 12px;
    border: 1px dashed var(--glass-border);
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.75rem;
    cursor: pointer;
    white-space: nowrap;
    flex-shrink: 0;
    transition: all 0.15s;
  }

  .itb-new:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    background: rgba(122, 184, 230, 0.04);
  }
</style>
```

## Important Notes

This component renders ONLY the tab bar and collapse handle. It does NOT render the drawer content (the `InquiryView`). The parent `ResearchFocusView` (86l9.4) handles:
1. The `isDrawerOpen` state toggle logic
2. Rendering the `InquiryView` inside a drawer `<div>` with CSS transition
3. Adjusting the graph area height when the drawer is open

The `onSelectInquiry` callback in the parent does:
- If `id === activeInquiryId && isDrawerOpen` → close drawer (set `isDrawerOpen = false`)
- Else → set `activeInquiryId = id` and `isDrawerOpen = true`

## What NOT to Do

- Do NOT render `InquiryView` inside this component — it only renders the tab bar
- Do NOT import from any stores — this is a pure presentational component
- Do NOT use a vertical tab layout — tabs are horizontal, scrollable
- Do NOT add drag-and-drop reordering — not in this phase
- Do NOT make the bar taller than 48px when collapsed
- Do NOT hide the graph when drawer is open — the parent CSS handles this

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui

# Check file exists
test -f src/lib/components/focus/InquiryThreadBar.svelte && echo "OK"

# Check it does NOT import InquiryView
! grep -q "InquiryView" src/lib/components/focus/InquiryThreadBar.svelte && echo "GOOD: no InquiryView import"

# Check it does NOT import from stores
! grep -q "stores/" src/lib/components/focus/InquiryThreadBar.svelte && echo "GOOD: no store imports"

# Type check
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
