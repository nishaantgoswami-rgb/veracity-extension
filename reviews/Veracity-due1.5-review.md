### Status: NEEDS_CHANGES

### Issue 1 (critical — stop)
File: crates/desktop/ui/src/lib/stores/focusSelection.svelte.ts
Problem: The store file is **empty** (0 bytes). The spec requires copying the TypeScript class exactly. The file was created but never populated. All downstream wiring is non-functional because `focusSelection` is an empty object.
Fix: Write the full `FocusSelectionStore` class (export type, class with $state fields and action methods, singleton export, factory function) into this file exactly as shown in the spec.

### Issue 2 (highest priority)
File: crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte:142
Problem: `handleReviewItem` does `selectedNodeId = relatedNode.id` — but `selectedNodeId` is not declared as a local variable. The correct call is `focusSelection.selectNode(relatedNode.id)`. This will cause a runtime ReferenceError.
Fix: Replace `selectedNodeId = relatedNode.id` with `focusSelection.selectNode(relatedNode.id)`.

### Issue 3
File: crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte
Problem: The view mode toggle UI (`.fv-view-toggle` with Graph/Matrix/Timeline buttons) is completely absent. The spec requires a toggle in the top bar. No `viewMode` derived state or `handleViewToggle` function exists.
Fix: Add `let viewMode = $derived(focusSelection.activeView)`, `function handleViewToggle(mode: FocusViewMode)`, and the toggle HTML markup in the top bar section.

### Issue 4
File: crates/desktop/ui/src/lib/components/focus/InvestigationFocusView.svelte
Problem: `highlightedNodeIds={focusSelection.highlightedNodeIds}` is never passed to `KnowledgeGraphCanvas`, `MatrixView`, or `FocusTimelineView`. The hypothesis-highlight feature has no effect.
Fix: Add `highlightedNodeIds={focusSelection.highlightedNodeIds}` to each of the three child view components in the template.

### Issue 5
File: crates/desktop/ui/src/lib/components/focus/KnowledgeGraphCanvas.svelte
Problem: The canvas does not accept a `highlightedNodeIds?: Set<string>` prop. The neighborhood-dimming logic in the D3 render path does not check `highlightedNodeIds`.
Fix: Add `highlightedNodeIds?: Set<string>` to Props, destructure it, and extend the D3 opacity logic to apply `DIM_OPACITY (0.1)` to nodes/edges not in the highlighted set when `highlightedNodeIds` is non-empty.

### Issue 6
File: crates/desktop/ui/src/lib/components/focus/MatrixView.svelte
Problem: No `highlightedNodeIds` prop. Rows/cells not in the highlighted set are not dimmed when hypothesis selection is active.
Fix: Add `highlightedNodeIds?: Set<string>` to Props, destructure it. In the template, apply `opacity: 0.15` to rows where no cell node is in `highlightedNodeIds` (when `highlightedNodeIds.size > 0`).

### Issue 7
File: crates/desktop/ui/src/lib/components/focus/FocusTimelineView.svelte
Problem: No `highlightedNodeIds` prop. Dots for non-highlighted nodes are not dimmed during hypothesis selection.
Fix: Add `highlightedNodeIds?: Set<string>` to Props, destructure it. In the `.ftv-dot` class, apply `opacity: 0.15` when `highlightedNodeIds.size > 0` and the node is not in the set.

### Summary
The store file was created but left empty — nothing works without it. Beyond that, the parent `InvestigationFocusView` is missing the view-mode toggle UI, the `highlightedNodeIds` prop pass-through, and has one direct variable assignment bug. Each of the three view children also needs the new prop and dimming logic added.
