# Veracity-kz7g.1 Review

### Status: NEEDS_CHANGES

---

### Issue 1 (highest priority)
File: `crates/desktop/ui/src/lib/components/Sidebar.svelte:162-200`
Problem: The Sidebar still displays 8 view buttons (Monitor, Workbench, Workspaces, Updates, Sourcebook, Scout, Archive, Settings) instead of the canonical 4 primary destinations. The spec explicitly states "Remove or demote competing top-level destinations such as feed-first, sourcebook-first, scout/discover, and archive/export-first navigation." Sourcebook, Scout, and Archive buttons remain as primary navigation items.
Fix: Remove the Sourcebook (`sources`), Scout (`discover`), and Archive (`exports`) buttons from the view switcher. Only Workbench, Workspaces, Monitor, and Settings should appear as top-level buttons.

---

### Issue 2
File: `crates/desktop/ui/src/lib/components/Sidebar.svelte:12`
Problem: The `currentView` Props type still declares 9 options: `'feed' | 'research' | 'library' | 'workspace_detail' | 'sources' | 'discover' | 'exports' | 'settings' | 'monitor'`. This enum should be narrowed to match the canonical spine vocabulary.
Fix: Update the type to only include canonical views: `'workbench' | 'workspaces' | 'workspace_detail' | 'monitor' | 'settings'`. Consider renaming 'feed'→'monitor' and 'research'→'workbench' to align with the canonical vocabulary.

---

### Issue 3
File: `crates/desktop/ui/src/App.svelte:703-785`
Problem: The `{:else if currentView === 'sources'}` block (lines 703-762) and `{:else if currentView === 'discover'}` block (lines 769-785) still render as top-level views. FeedDiscovery is still imported and used at line 780. These competing destinations violate the spec.
Fix: Remove the `{:else if currentView === 'sources'}` and `{:else if currentView === 'discover'}` branches from App.svelte. Remove the unused `FeedDiscovery` import. Move Sourcebook functionality (subscription management) to Settings as a sub-panel, and move Scout/FeedDiscovery to a button within Monitor or Workspaces.

---

### Issue 4
File: `crates/desktop/ui/src/App.svelte:543`
Problem: `handleAddFeed()` still sets `currentView = 'discover'` which is now a dead route after removing the discover view.
Fix: Change `currentView = 'discover'` to navigate to an appropriate canonical destination, or remove the function if it's no longer needed.

---

### Summary

The implementation successfully addressed 4 of the 5 issues from the previous review:
- Removed dead `ExportsView` import and exports route ✅
- Changed "casefile" terminology to "workspace" in all user-facing messages ✅
- Fixed Workspaces button active state to include `workspace_detail` ✅
- Removed the standalone `showFeedDiscovery` modal overlay mode ✅

However, Issues 1-4 above must be resolved before this bead can be approved:
1. Remove Sourcebook, Scout, and Archive buttons from the primary Sidebar navigation
2. Narrow the view enum to only canonical spine values
3. Remove the `sources` and `discover` top-level view branches from App.svelte routing
4. Fix the orphaned `handleAddFeed` function

The core navigation structure is close to spec-compliant: Workbench is the default, the sidebar labels use "Workspaces" correctly, and the investigation sidebar is properly demoted. The remaining work is removing the 3 competing top-level destinations from the sidebar and routing logic.
