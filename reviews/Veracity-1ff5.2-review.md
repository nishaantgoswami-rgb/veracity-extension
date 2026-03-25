### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte:459
Problem: `filteredInquiries` is declared (line 32) but never used. The Sidebar receives `{inquiries}` instead of `filteredInquiries`, so the search filter has no effect.
Fix: Change `<Sidebar {inquiries} ...>` to `<Sidebar inquiries={filteredInquiries} ...>`.

### Issue 2
File: crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte
Problem: Spec explicitly states "Do NOT modify Sidebar.svelte", but this file was modified to accept an `inquiries` prop. This violates the spec constraint.
Fix: Either (a) revert the Sidebar change and filter within InvestigationWorkspace by making Sidebar accept a filter function prop, or (b) update the spec to allow Sidebar modification. If keeping the Sidebar change, ensure the `inquiries` prop is used correctly (see Issue 1).

### Issue 3
File: crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte:498,499
Problem: The modal-overlay div and close button lack proper ARIA attributes for accessibility.
Fix: Add `role="dialog"` and `aria-modal="true"` to the modal-content div. Add `aria-label="Close settings"` to the close button.

### Summary
The Settings button implementation is complete and working. The Search button has a critical bug where `filteredInquiries` is created but never passed to the Sidebar — the filter variable exists but has zero effect. Additionally, Sidebar.svelte was modified despite the spec prohibiting changes to that file. Fix the prop name to `inquiries={filteredInquiries}` to make search functional.
