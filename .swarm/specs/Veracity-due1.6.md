# due1.6 — "Highlight by inquiry" filter mode

## Overview

Add a toolbar dropdown that lets users highlight nodes contributed by specific inquiries. This is a temporary visual lens that dims everything except nodes from the selected inquiry/inquiries.

## Target Files

1. Update `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` — add toolbar dropdown
2. Update `crates/desktop/ui/src/lib/components/focus/MatrixView.svelte` — highlight matching rows
3. Update `crates/desktop/ui/src/lib/components/focus/FocusTimelineView.svelte` — highlight matching dots

## Reference

- Read `crates/desktop/ui/src/lib/components/investigation/ClaimsPanel.svelte` for filter pill pattern
- Read `crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte` for existing toolbar area and highlighting logic
- Read `crates/desktop/ui/src/lib/stores/focusSelection.svelte.ts` (due1.5) for shared state pattern

## What To Do

### Part 1: Inquiry Highlight State

### Add to `focusSelection.svelte.ts`

Append these fields and methods to the `FocusSelectionStore` class:

```typescript
  // Inquiry filter highlight
  highlightedInquiryIds: Set<string> = $state(new Set());

  toggleInquiryHighlight(inquiryId: string) {
    const next = new Set(this.highlightedInquiryIds);
    if (next.has(inquiryId)) {
      next.delete(inquiryId);
    } else {
      next.add(inquiryId);
    }
    this.highlightedInquiryIds = next;
  }

  clearInquiryHighlights() {
    this.highlightedInquiryIds = new Set();
  }

  isInquiryHighlighted(inquiryId: string): boolean {
    return this.highlightedInquiryIds.has(inquiryId);
  }
```

## Part 2: Graph Canvas Toolbar

### New Prop

Add to KnowledgeGraphCanvas `Props`:

```typescript
linkedInquiries?: { id: string; title: string }[];
highlightedInquiryIds?: Set<string>;
onToggleInquiryHighlight?: (inquiryId: string) => void;
onClearInquiryHighlights?: () => void;
```

### Toolbar UI

Add a toolbar overlay at the top of the canvas (inside `.kg-canvas`, above the SVG):

```svelte
{#if linkedInquiries && linkedInquiries.length > 0}
  <div class="kg-toolbar">
    <span class="kg-toolbar-label">Highlight by inquiry:</span>
    <div class="kg-inquiry-chips">
      {#each linkedInquiries as inquiry}
        <button
          class="kg-inquiry-chip"
          class:active={highlightedInquiryIds?.has(inquiry.id)}
          onclick={() => onToggleInquiryHighlight?.(inquiry.id)}
        >
          {inquiry.title}
        </button>
      {/each}
    </div>
    {#if highlightedInquiryIds && highlightedInquiryIds.size > 0}
      <button
        class="kg-clear-filter-btn"
        onclick={() => onClearInquiryHighlights?.()}
      >
        Clear
      </button>
    {/if}
  </div>
{/if}
```

### Styling

```css
.kg-toolbar {
  position: absolute;
  top: 8px;
  left: 8px;
  right: 8px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  background: rgba(var(--bg-primary-rgb, 18, 18, 18), 0.85);
  backdrop-filter: blur(8px);
  border: 1px solid var(--glass-border);
  border-radius: 8px;
  z-index: 10;
  flex-wrap: wrap;
}

.kg-toolbar-label {
  font-size: 0.72rem;
  font-weight: 600;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.04em;
  white-space: nowrap;
}

.kg-inquiry-chips {
  display: flex;
  gap: 4px;
  flex-wrap: wrap;
  flex: 1;
}

.kg-inquiry-chip {
  font-size: 0.72rem;
  padding: 3px 8px;
  border: 1px solid var(--glass-border);
  border-radius: 12px;
  background: transparent;
  color: var(--text-tertiary);
  cursor: pointer;
  transition: all 0.15s;
  white-space: nowrap;
  max-width: 150px;
  overflow: hidden;
  text-overflow: ellipsis;
}

.kg-inquiry-chip:hover {
  border-color: var(--glass-border-hover);
  color: var(--text-secondary);
}

.kg-inquiry-chip.active {
  background: rgba(122, 184, 230, 0.15);
  border-color: var(--accent-primary);
  color: var(--accent-primary);
}

.kg-clear-filter-btn {
  font-size: 0.68rem;
  padding: 3px 8px;
  border: none;
  border-radius: 4px;
  background: rgba(224, 109, 95, 0.12);
  color: var(--accent-danger);
  cursor: pointer;
  transition: background 0.12s;
}

.kg-clear-filter-btn:hover {
  background: rgba(224, 109, 95, 0.2);
}
```

### Highlighting Logic in Graph Canvas

Modify the `updateHighlighting` function to incorporate inquiry filtering:

When `highlightedInquiryIds` is non-empty:
1. Nodes with `provenance_id` in `highlightedInquiryIds` → full opacity + accent border (2px `var(--accent-primary)`)
2. All other nodes → dimmed (opacity 0.1)
3. Edges where both endpoints are highlighted → normal opacity
4. Edges where either endpoint is not highlighted → dimmed (opacity 0.05)
5. This mode takes precedence over neighborhood highlighting (selection highlighting is secondary to inquiry filtering)

```typescript
function updateHighlighting(linkElements, nodeElements, labelElements) {
  // Priority: inquiry highlight > node selection > default
  const inquiryFilterActive = highlightedInquiryIds && highlightedInquiryIds.size > 0;

  if (inquiryFilterActive) {
    const matchingNodeIds = new Set(
      nodes.filter(n => n.provenance_id && highlightedInquiryIds!.has(n.provenance_id))
           .map(n => n.id)
    );

    nodeElements.attr('opacity', (d: SimNode) =>
      matchingNodeIds.has(d.id) ? Math.max(MIN_OPACITY, d.data.confidence_score) : 0.1
    ).attr('stroke', (d: SimNode) =>
      matchingNodeIds.has(d.id) ? 'var(--accent-primary)' : 'var(--bg-primary)'
    ).attr('stroke-width', (d: SimNode) =>
      matchingNodeIds.has(d.id) ? 2.5 : 1
    );

    linkElements.attr('opacity', (d: SimLink) => {
      const sId = typeof d.source === 'object' ? (d.source as SimNode).id : d.source;
      const tId = typeof d.target === 'object' ? (d.target as SimNode).id : d.target;
      return matchingNodeIds.has(sId as string) && matchingNodeIds.has(tId as string) ? 0.6 : 0.05;
    });

    labelElements.attr('opacity', (d: SimNode) =>
      matchingNodeIds.has(d.id) ? 1 : 0.1
    );
    return;
  }

  // ... existing selection highlighting logic unchanged
}
```

## Part 3: Matrix View Highlighting

### New Prop

Add to MatrixView `Props`:

```typescript
highlightedInquiryIds?: Set<string>;
```

### Behavior

When `highlightedInquiryIds` is non-empty:
- Rows corresponding to highlighted inquiries get full opacity
- Other rows get `opacity: 0.15`
- Apply via a CSS class `.mv-row-dimmed` on the `<tr>`

```svelte
<tr
  class="mv-row"
  class:mv-row-dimmed={highlightedInquiryIds && highlightedInquiryIds.size > 0 && !highlightedInquiryIds.has(inquiry.id)}
>
```

```css
.mv-row-dimmed {
  opacity: 0.15;
  pointer-events: none;
}
```

## Part 4: Timeline View Highlighting

### New Prop

Add to FocusTimelineView `Props`:

```typescript
highlightedInquiryIds?: Set<string>;
```

### Behavior

When `highlightedInquiryIds` is non-empty:
- Node dots with `provenance_id` in `highlightedInquiryIds` get full opacity + accent ring
- Other node dots get `opacity: 0.1`
- Apply via conditional class on each dot button

## Part 5: Parent Wiring

In the Focus parent component (ResearchFocusView / InvestigationFocusView), wire the store's inquiry highlight methods:

```svelte
<KnowledgeGraphCanvas
  {nodes}
  {edges}
  selectedNodeId={focusSelection.selectedNodeId}
  onSelectNode={handleSelectNode}
  {linkedInquiries}
  highlightedInquiryIds={focusSelection.highlightedInquiryIds}
  onToggleInquiryHighlight={(id) => focusSelection.toggleInquiryHighlight(id)}
  onClearInquiryHighlights={() => focusSelection.clearInquiryHighlights()}
/>

<MatrixView
  ...
  highlightedInquiryIds={focusSelection.highlightedInquiryIds}
/>

<FocusTimelineView
  ...
  highlightedInquiryIds={focusSelection.highlightedInquiryIds}
/>
```

## What NOT to Do

- Do NOT make the inquiry highlight the default state — it is an opt-in lens that starts with no inquiries selected
- Do NOT remove the inquiry chips from the toolbar when the user switches views — they persist (state is in the store)
- Do NOT allow inquiry highlighting AND node selection highlighting simultaneously in the graph — inquiry filter takes precedence
- Do NOT add the toolbar to the Matrix or Timeline views — only the graph canvas has the chip selector; the matrix/timeline just react to the shared state
- Do NOT use a multi-select dropdown — use inline chip buttons (like ClaimsPanel filter pills)
- Do NOT truncate inquiry titles to fewer than 20 characters — show up to 150px with ellipsis overflow
- Do NOT create a separate store for inquiry highlighting — add to the existing `FocusSelectionStore`

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui
grep "highlightedInquiryIds" src/lib/stores/focusSelection.svelte.ts && echo "Store updated OK"
grep "kg-toolbar" src/lib/components/focus/KnowledgeGraphCanvas.svelte && echo "Toolbar OK"
grep "highlightedInquiryIds" src/lib/components/focus/MatrixView.svelte && echo "Matrix wired OK"
grep "highlightedInquiryIds" src/lib/components/focus/FocusTimelineView.svelte && echo "Timeline wired OK"
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
