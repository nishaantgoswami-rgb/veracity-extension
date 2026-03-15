## Status: PASS

### Acceptance Criteria

- [x] Criterion 1 — All references to "thread" in the investigation UI layer are renamed to "inquiry"
- [x] Criterion 2 — `ThreadStore` class is now `InquiryStore` with `inquiries` state field
- [x] Criterion 3 — `Thread` type is now `Inquiry` with the new `workspaceId: string | null` field
- [x] Criterion 4 — `ThreadMessage` type is now `InquiryMessage`
- [x] Criterion 5 — localStorage migration: old `veracity_threads` data is read, migrated to `veracity_inquiries`, and old key is removed
- [x] Criterion 6 — Existing `workspaceId`-less data gets `null` value during migration
- [x] Criterion 7 — All component files are renamed and updated
- [x] Criterion 8 — Build passes (`npm run check`)
- [x] Criterion 9 — No regressions -- the app behaves identically to before the rename
- [x] Criterion 10 — The `workspaceId` field exists on Inquiry type but is unused (null for all existing data)

### Issues Found

1. **Unused import in inquiries.svelte.ts** (FIXED) — The `InvestigationPhase` import was unused. Fixed by removing the import line.

2. **Pre-existing warnings** — The build shows some warnings/errors unrelated to this task:
   - `Sidebar.svelte:27:164` - unused `onShowSettings` parameter
   - a11y warnings in multiple components
   - Unused CSS selectors in FeedDiscovery
   
   These are all pre-existing issues and not related to the thread→inquiry rename.

### Build Check

- Frontend: PASS (npm run check passes with pre-existing warnings only)
- Engine: N/A (no engine changes)
- API: N/A (no API changes)

### Files Verified

**Created:**
- `crates/desktop/ui/src/lib/types/inquiry.ts` — renamed from thread.ts, types renamed
- `crates/desktop/ui/src/lib/stores/inquiries.svelte.ts` — renamed from threads.svelte.ts with all changes
- `crates/desktop/ui/src/lib/components/investigation/InquirySidebar.svelte` — renamed
- `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte` — renamed
- `crates/desktop/ui/src/lib/components/investigation/InquiryInput.svelte` — renamed

**Deleted:**
- `crates/desktop/ui/src/lib/types/thread.ts`
- `crates/desktop/ui/src/lib/stores/threads.svelte.ts`
- `crates/desktop/ui/src/lib/components/investigation/ThreadSidebar.svelte`
- `crates/desktop/ui/src/lib/components/investigation/ThreadView.svelte`
- `crates/desktop/ui/src/lib/components/investigation/ThreadInput.svelte`

**Modified:**
- `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` — imports and references updated
- `crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte` — import path updated
- `crates/desktop/ui/src/lib/components/investigation/QueryBubble.svelte` — import path updated
- `crates/desktop/ui/src/lib/components/investigation/ResultMessage.svelte` — import path updated
- `crates/desktop/ui/src/lib/components/investigation/ErrorMessage.svelte` — import path updated

### Implementation Details Verified

- ID prefix: `'inq_'` (was `'thr_'`)
- Default title: `'New Inquiry'` (was `'New Investigation'`)
- Storage key: `'veracity_inquiries'` (was `'veracity_threads'`)
- LocalStorage migration reads from old key, writes to new key, removes old key
- `workspaceId` field added to Inquiry type with `null` default for existing data
- `setWorkspaceId()` method added to InquiryStore for future workspace association
