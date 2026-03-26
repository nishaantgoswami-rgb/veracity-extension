# due1.5 — Synchronized Selection Across Views

## Overview

Create a shared selection store so that selecting a node in the graph canvas highlights it in the matrix, timeline, and inspector — and vice versa. Selection persists across view switches.

## Target Files

1. Create `crates/desktop/ui/src/lib/stores/focusSelection.svelte.ts`
2. Update `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` — wire to store
3. Update `crates/desktop/ui/src/lib/components/focus/MatrixView.svelte` — wire to store
4. Update `crates/desktop/ui/src/lib/components/focus/FocusTimelineView.svelte` — wire to store

## Reference

- Read `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` for current `selectedNodeId` / `onSelectNode` prop pattern
- Read `crates/desktop/ui/src/lib/components/focus/MatrixView.svelte` (due1.1) for same prop pattern
- Read `crates/desktop/ui/src/lib/components/focus/FocusTimelineView.svelte` (due1.2) for same prop pattern

## What To Do

### Part 1: Selection Store

### File: `crates/desktop/ui/src/lib/stores/focusSelection.svelte.ts`

```typescript
/**
 * Shared selection state for Focus views.
 *
 * All views (Graph, Matrix, Timeline, Inspector) read from this store.
 * When any view changes selection, all others react.
 */

export type FocusViewMode = 'graph' | 'matrix' | 'timeline';

class FocusSelectionStore {
  // Core selection
  selectedNodeId: string | null = $state(null);
  highlightedNodeIds: Set<string> = $state(new Set());
  activeView: FocusViewMode = $state('graph');

  // Hypothesis selection (Investigation Focus only)
  selectedHypothesisId: string | null = $state(null);

  // --- Actions ---

  selectNode(id: string | null) {
    this.selectedNodeId = id;
    // Clear hypothesis selection when a node is directly selected
    if (id !== null) {
      this.selectedHypothesisId = null;
    }
  }

  clearSelection() {
    this.selectedNodeId = null;
    this.highlightedNodeIds = new Set();
    this.selectedHypothesisId = null;
  }

  highlightNodes(ids: string[]) {
    this.highlightedNodeIds = new Set(ids);
  }

  clearHighlights() {
    this.highlightedNodeIds = new Set();
  }

  setActiveView(view: FocusViewMode) {
    this.activeView = view;
    // Selection persists across view switches — do NOT clear it here
  }

  selectHypothesis(id: string | null, linkedNodeIds: string[] = []) {
    this.selectedHypothesisId = id;
    if (id !== null) {
      // Highlight all nodes linked to the selected hypothesis
      this.highlightedNodeIds = new Set(linkedNodeIds);
      // Clear direct node selection
      this.selectedNodeId = null;
    } else {
      this.highlightedNodeIds = new Set();
    }
  }
}

// Singleton instance — one per focus view
export const focusSelection = new FocusSelectionStore();

// Factory for when we need multiple focus views open (future)
export function createFocusSelection(): FocusSelectionStore {
  return new FocusSelectionStore();
}
```

Copy the above TypeScript **exactly** into the file.

## Part 2: Wire Store to Views

### Update Pattern

Each view component currently receives `selectedNodeId` and `onSelectNode` as props. The change is:

1. **Parent components** (ResearchFocusView, InvestigationFocusView) import the store and pass its values as props to children. This keeps child components "prop-driven" (testable) while the parent orchestrates via the store.

2. **Do NOT make child components import the store directly** — keep them as pure prop-driven components. The store is consumed only in the parent layout components.

### Changes to Parent Components

In `ResearchFocusView.svelte` and `InvestigationFocusView.svelte` (created in Phase 2 and Phase 3 respectively), the parent must:

```typescript
import { focusSelection } from '../../stores/focusSelection.svelte';

// View mode toggle
let viewMode = $derived(focusSelection.activeView);

function handleViewToggle(mode: FocusViewMode) {
  focusSelection.setActiveView(mode);
}

function handleSelectNode(id: string | null) {
  focusSelection.selectNode(id);
}
```

And pass to children:

```svelte
{#if viewMode === 'graph'}
  <KnowledgeGraphCanvas
    {nodes}
    {edges}
    selectedNodeId={focusSelection.selectedNodeId}
    onSelectNode={handleSelectNode}
  />
{:else if viewMode === 'matrix'}
  <MatrixView
    {nodes}
    {edges}
    selectedNodeId={focusSelection.selectedNodeId}
    onSelectNode={handleSelectNode}
    {linkedInquiries}
  />
{:else if viewMode === 'timeline'}
  <FocusTimelineView
    {nodes}
    {edges}
    {activities}
    selectedNodeId={focusSelection.selectedNodeId}
    onSelectNode={handleSelectNode}
  />
{/if}
```

### View Mode Toggle UI

Add a view mode toggle in the top bar of the Focus view:

```svelte
<div class="fv-view-toggle">
  <button
    class="fv-view-btn"
    class:active={viewMode === 'graph'}
    onclick={() => handleViewToggle('graph')}
  >
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <circle cx="12" cy="12" r="3"/><circle cx="4" cy="4" r="2"/><circle cx="20" cy="4" r="2"/>
      <line x1="6" y1="5" x2="10" y2="10"/><line x1="18" y1="5" x2="14" y2="10"/>
    </svg>
    Graph
  </button>
  <button
    class="fv-view-btn"
    class:active={viewMode === 'matrix'}
    onclick={() => handleViewToggle('matrix')}
  >
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <rect x="3" y="3" width="7" height="7"/><rect x="14" y="3" width="7" height="7"/>
      <rect x="3" y="14" width="7" height="7"/><rect x="14" y="14" width="7" height="7"/>
    </svg>
    Matrix
  </button>
  <button
    class="fv-view-btn"
    class:active={viewMode === 'timeline'}
    onclick={() => handleViewToggle('timeline')}
  >
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
      <line x1="3" y1="12" x2="21" y2="12"/><circle cx="7" cy="12" r="2"/>
      <circle cx="13" cy="12" r="2"/><circle cx="19" cy="12" r="2"/>
    </svg>
    Timeline
  </button>
</div>
```

### Highlighting in Views

When `focusSelection.highlightedNodeIds` is non-empty (e.g., from hypothesis selection), views must dim non-highlighted nodes:

- **Graph**: already supports this via the neighborhood highlighting mechanism — extend to also check `highlightedNodeIds`
- **Matrix**: highlight rows/cells that contain highlighted nodes; dim others
- **Timeline**: highlight dots for highlighted nodes; dim others

To support this, add a new optional prop to each view:

```typescript
highlightedNodeIds?: Set<string>;
```

Pass it from the parent: `highlightedNodeIds={focusSelection.highlightedNodeIds}`

In each view, when `highlightedNodeIds` is non-empty AND `highlightedNodeIds.size > 0`, apply dimming to non-highlighted elements (opacity 0.15 for dimmed, full opacity for highlighted).

## What NOT to Do

- Do NOT make child view components import the store directly — props flow down from parent
- Do NOT clear selection on view switch — selection MUST persist across switches
- Do NOT create separate selection states per view — there is ONE shared selection
- Do NOT use Svelte context API for this — use a module-level singleton (simpler, no provider needed)
- Do NOT add `$effect` in child components to watch the store — they receive props, the parent manages the store
- Do NOT add keyboard shortcuts in this task — that is a separate concern
- Do NOT modify the Inspector panel here — it already receives `selectedNodeId` as a prop

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
test -f src/lib/stores/focusSelection.svelte.ts && echo "Store OK"
grep "FocusSelectionStore" src/lib/stores/focusSelection.svelte.ts && echo "Class OK"
grep "selectedNodeId" src/lib/stores/focusSelection.svelte.ts && echo "Selection OK"
grep "highlightedNodeIds" src/lib/stores/focusSelection.svelte.ts && echo "Highlights OK"
grep "activeView" src/lib/stores/focusSelection.svelte.ts && echo "View mode OK"
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
