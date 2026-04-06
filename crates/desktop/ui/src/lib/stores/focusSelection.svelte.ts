/**
 * Shared selection state for Focus views.
 *
 * All views (Graph, Matrix, Timeline, Inspector) read from this store.
 * When any view changes selection, all others react.
 */

export type FocusViewMode = 'desk' | 'graph' | 'matrix' | 'timeline';

class FocusSelectionStore {
  // Core selection
  selectedNodeId: string | null = $state(null);
  highlightedNodeIds: Set<string> = $state(new Set());
  activeView: FocusViewMode = $state('desk');

  // Hypothesis selection (Investigation Focus only)
  selectedHypothesisId: string | null = $state(null);

  // Inquiry filter highlight
  highlightedInquiryIds: Set<string> = $state(new Set());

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
}

// Singleton instance — one per focus view
export const focusSelection = new FocusSelectionStore();

// Factory for when we need multiple focus views open (future)
export function createFocusSelection(): FocusSelectionStore {
  return new FocusSelectionStore();
}
