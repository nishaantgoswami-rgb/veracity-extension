# Task 1: Rename Threads to Inquiries + Update Data Model

## Overview

Pure rename/refactor across the frontend codebase. No new features, no behavioral changes. Every reference to "thread" in the investigation UI layer becomes "inquiry". This establishes the vocabulary for the three-mode architecture (Inquiry / Research / Investigation).

## Dependencies

- None. This is the first task and blocks tasks 2, 3, 4, 7.

## Files to Modify

### 1. Rename type file: `thread.ts` -> `inquiry.ts`

**Source:** `crates/desktop/ui/src/lib/types/thread.ts`
**Target:** `crates/desktop/ui/src/lib/types/inquiry.ts`

Rename all types:

| Old Name | New Name |
|---|---|
| `ThreadMessage` | `InquiryMessage` |
| `QueryMessage` | `QueryMessage` (unchanged -- it's query-specific, not thread-specific) |
| `ProgressMessage` | `ProgressMessage` (unchanged) |
| `ResultMessage` | `ResultMessage` (unchanged) |
| `ErrorMessage` | `ErrorMessage` (unchanged) |
| `Thread` | `Inquiry` |
| `QueuedQuery` | `QueuedQuery` (unchanged) |
| `ActivityEntry` | `ActivityEntry` (unchanged) |
| `ActivityKind` | `ActivityKind` (unchanged) |

Only `ThreadMessage` and `Thread` actually contain the word "thread".

Add the `workspaceId` field to the `Inquiry` type:

```typescript
export interface Inquiry {
  id: string;
  title: string;
  createdAt: number;
  updatedAt: number;
  messages: InquiryMessage[];
  queue: QueuedQuery[];
  activeInvestigationId: string | null;
  workspaceId: string | null;  // NEW: for future workspace association
}
```

The discriminated union rename:

```typescript
// Old
export type ThreadMessage = QueryMessage | ProgressMessage | ResultMessage | ErrorMessage;

// New
export type InquiryMessage = QueryMessage | ProgressMessage | ResultMessage | ErrorMessage;
```

### 2. Rename store file: `threads.svelte.ts` -> `inquiries.svelte.ts`

**Source:** `crates/desktop/ui/src/lib/stores/threads.svelte.ts`
**Target:** `crates/desktop/ui/src/lib/stores/inquiries.svelte.ts`

Changes:

1. **Import path**: `'../types/thread'` -> `'../types/inquiry'`
2. **Import types**: `Thread, ThreadMessage` -> `Inquiry, InquiryMessage`
3. **Storage key constant**: `'veracity_threads'` -> `'veracity_inquiries'`
4. **Max constant**: `MAX_THREADS` -> `MAX_INQUIRIES` (value stays 30)
5. **Class name**: `ThreadStore` -> `InquiryStore`
6. **State field**: `threads = $state<Thread[]>(...)` -> `inquiries = $state<Inquiry[]>(...)`
7. **All method names**:
   - `createThread()` -> `createInquiry()`
   - `deleteThread(threadId)` -> `deleteInquiry(inquiryId)`
   - All parameters: `threadId` -> `inquiryId`
8. **Internal variables**: all `threads` -> `inquiries`, all `thread` -> `inquiry`
9. **Export**: `export const threadStore = new ThreadStore()` -> `export const inquiryStore = new InquiryStore()`
10. **ID prefix**: `'thr_'` -> `'inq_'`
11. **Default title**: `'New Investigation'` -> `'New Inquiry'`

**localStorage migration** -- Add to `loadFromStorage()`:

```typescript
function loadFromStorage(): Inquiry[] {
  try {
    // Migrate from old key if needed
    const oldRaw = localStorage.getItem('veracity_threads');
    if (oldRaw) {
      localStorage.setItem('veracity_inquiries', oldRaw);
      localStorage.removeItem('veracity_threads');
    }

    const raw = localStorage.getItem(STORAGE_KEY);
    const inquiries: Inquiry[] = raw ? JSON.parse(raw) : [];
    for (const inquiry of inquiries) {
      // Add workspaceId if missing (migration)
      if (!('workspaceId' in inquiry)) {
        (inquiry as any).workspaceId = null;
      }
      if (inquiry.messages.length > 0) {
        const last = inquiry.messages[inquiry.messages.length - 1];
        if (last.kind === 'progress') {
          inquiry.messages.push({
            kind: 'error',
            id: 'err_' + Date.now(),
            message: 'Investigation interrupted.',
            ts: Date.now(),
          });
        }
      }
      inquiry.activeInvestigationId = null;
    }
    return inquiries;
  } catch {
    return [];
  }
}
```

**New method** for workspace association (used by task 7):

```typescript
setWorkspaceId(inquiryId: string, workspaceId: string | null) {
  this.mutate(inquiries => inquiries.map(inq =>
    inq.id === inquiryId ? { ...inq, workspaceId } : inq
  ));
}
```

### 3. Rename component: `ThreadSidebar.svelte` -> `InquirySidebar.svelte`

**Source:** `crates/desktop/ui/src/lib/components/investigation/ThreadSidebar.svelte`
**Target:** `crates/desktop/ui/src/lib/components/investigation/InquirySidebar.svelte`

Changes:
- Import: `threadStore` -> `inquiryStore`
- Import types: `Thread` -> `Inquiry`
- All template references: `threadStore.threads` -> `inquiryStore.inquiries`
- All variable names: `thread` -> `inquiry`, `threadId` -> `inquiryId`
- All event handler names if they reference threads
- CSS class prefixes: if any use `thread-*`, rename to `inquiry-*`

### 4. Rename component: `ThreadView.svelte` -> `InquiryView.svelte`

**Source:** `crates/desktop/ui/src/lib/components/investigation/ThreadView.svelte`
**Target:** `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte`

Same pattern of renames:
- Import paths and type names
- `threadStore` -> `inquiryStore`
- All `thread`/`Thread` references -> `inquiry`/`Inquiry`
- Props: if it receives a `thread` prop, rename to `inquiry`

### 5. Rename component: `ThreadInput.svelte` -> `InquiryInput.svelte`

**Source:** `crates/desktop/ui/src/lib/components/investigation/ThreadInput.svelte`
**Target:** `crates/desktop/ui/src/lib/components/investigation/InquiryInput.svelte`

Same rename pattern.

### 6. Update `InvestigationWorkspace.svelte`

**File:** `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

Changes:
- Import paths: `ThreadSidebar` -> `InquirySidebar`, `ThreadView` -> `InquiryView`, `ThreadInput` -> `InquiryInput`
- Import: `threadStore` -> `inquiryStore`
- All references: `threadStore.threads` -> `inquiryStore.inquiries`
- Variable names: `selectedThreadId` -> `selectedInquiryId`, etc.
- Component usage in template: `<ThreadSidebar>` -> `<InquirySidebar>`, etc.

### 7. Update `InlineProgress.svelte`

**File:** `crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte`

Changes:
- Import type: `ThreadMessage` (if used) -> `InquiryMessage`
- Import path: `'../../types/thread'` -> `'../../types/inquiry'`
- Any variable names referencing threads

### 8. Update `QueryBubble.svelte`

**File:** `crates/desktop/ui/src/lib/components/investigation/QueryBubble.svelte`

Changes:
- Import: `import type { QueryMessage } from '../../types/thread'` -> `'../../types/inquiry'`
- No type name changes needed (QueryMessage stays the same)

### 9. Update `ResultMessage.svelte`

**File:** `crates/desktop/ui/src/lib/components/investigation/ResultMessage.svelte`

Changes:
- Import: `import type { ResultMessage as ResultMsg } from '../../types/thread'` -> `'../../types/inquiry'`
- No type name changes needed

### 10. Update `ErrorMessage.svelte`

**File:** `crates/desktop/ui/src/lib/components/investigation/ErrorMessage.svelte`

Changes:
- Import: `import type { ErrorMessage as ErrorMsg } from '../../types/thread'` -> `'../../types/inquiry'`
- No type name changes needed

### 11. Update `investigation.ts` API

**File:** `crates/desktop/ui/src/lib/api/investigation.ts`

This file does NOT import from `thread.ts` directly -- it imports from `types/investigation.ts`. Verify and update only if needed.

## Implementation Steps

1. Create new files (`inquiry.ts`, `inquiries.svelte.ts`) with renamed content -- do NOT delete old files yet.
2. Update all importing components to use new paths and names.
3. Verify build passes with `npm run check` or the project's build command.
4. Delete old files (`thread.ts`, `threads.svelte.ts`, `ThreadSidebar.svelte`, `ThreadView.svelte`, `ThreadInput.svelte`).
5. Verify build passes again.

## Important Notes

- The `investigation.ts` API file imports from `'../types/investigation'`, NOT from `thread.ts`. Leave it alone unless it has thread references.
- The `types.ts` file at `crates/desktop/ui/src/lib/types.ts` contains workspace/research types that are separate from the thread types. Do not modify it.
- The `ResearchWorkspace.svelte` component uses its own message types (`ResearchMessage`), not `ThreadMessage`. Verify it has no thread imports.
- Use `git mv` for file renames to preserve history.

## Acceptance Criteria

1. All references to "thread" in the investigation UI layer are renamed to "inquiry"
2. `ThreadStore` class is now `InquiryStore` with `inquiries` state field
3. `Thread` type is now `Inquiry` with the new `workspaceId: string | null` field
4. `ThreadMessage` type is now `InquiryMessage`
5. localStorage migration: old `veracity_threads` data is read, migrated to `veracity_inquiries`, and old key is removed
6. Existing `workspaceId`-less data gets `null` value during migration
7. All component files are renamed and updated
8. Build passes (`npm run check` or equivalent)
9. No regressions -- the app behaves identically to before the rename
10. The `workspaceId` field exists on Inquiry type but is unused (null for all existing data)
