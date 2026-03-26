# 86l9.7 — Fix escalation to use Focus API + update Sidebar

## Overview

Update the escalation actions to create Focuses (via POST /focuses) instead of local-only workspaces. Update the Sidebar to show Focuses from the Focus store instead of workspace duplicates. Update routing in InvestigationWorkspace to pass `focusId` when rendering ResearchFocusView.

## Target Files

1. Modify `crates/desktop/ui/src/lib/actions/escalate.ts`
2. Modify `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte`
3. Modify `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

## Reference

- Read `crates/desktop/ui/src/lib/actions/escalate.ts` — current escalation logic (uses workspaceStore)
- Read `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte` — current sidebar (Research/Investigation sections use workspaceStore)
- Read `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` — routing logic
- Read `crates/desktop/ui/src/lib/stores/focuses.svelte.ts` (created in 86l9.5) — the new Focus store
- Read `crates/desktop/ui/src/lib/api/focus.ts` (created in 86l9.5) — the Focus API client

## What To Do

### Step 1: Update escalate.ts

Open `crates/desktop/ui/src/lib/actions/escalate.ts`.

Replace the ENTIRE file content with:

```typescript
/**
 * Escalation Actions
 *
 * Orchestration logic for promoting inquiries to Focus workspaces.
 * Uses the Focus API (not local workspace store).
 */

import { inquiryStore } from '../stores/inquiries.svelte';
import { focusStore } from '../stores/focuses.svelte';
import type { Inquiry } from '../types/inquiry';
import type { FocusType } from '../types/focus';

export interface EscalationResult {
  focusId: string;
  type: FocusType;
}

/**
 * Derive a focus title from an inquiry's conversation.
 * Uses the first user query as the title (truncated).
 */
function deriveTitle(inquiry: Inquiry): string {
  const firstQuery = inquiry.messages.find(m => m.kind === 'query');
  if (firstQuery && firstQuery.kind === 'query') {
    const text = firstQuery.query;
    return text.length > 60 ? text.slice(0, 57) + '...' : text;
  }
  return inquiry.title || 'Untitled Focus';
}

/**
 * Derive the focus statement from an inquiry's conversation.
 * Combines all user queries for a richer focus string.
 */
function deriveFocusStatement(inquiry: Inquiry): string {
  const queries = inquiry.messages
    .filter(m => m.kind === 'query')
    .map(m => m.kind === 'query' ? m.query : '')
    .join('; ');
  return queries || inquiry.title;
}

/**
 * Escalate an inquiry to a Research focus.
 * Creates a Focus via the API and links the inquiry.
 *
 * @param inquiryId - The ID of the inquiry to escalate
 * @returns Promise resolving to the escalation result
 */
export async function escalateToResearch(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create Focus via API
  const focus = await focusStore.createFocus('research', title, focusStatement);

  // 2. Link inquiry to focus
  await focusStore.linkInquiry(focus.id, inquiryId);

  // 3. Update inquiry's focusId (local store)
  inquiryStore.setWorkspaceId(inquiryId, focus.id);

  return { focusId: focus.id, type: 'research' };
}

/**
 * Escalate an inquiry to an Investigation focus.
 * Creates a Focus via the API and links the inquiry.
 *
 * @param inquiryId - The ID of the inquiry to escalate
 * @returns Promise resolving to the escalation result
 */
export async function escalateToInvestigation(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focusStatement = deriveFocusStatement(inquiry);

  // 1. Create Focus via API
  const focus = await focusStore.createFocus('investigation', title, focusStatement);

  // 2. Link inquiry to focus
  await focusStore.linkInquiry(focus.id, inquiryId);

  // 3. Update inquiry's focusId
  inquiryStore.setWorkspaceId(inquiryId, focus.id);

  return { focusId: focus.id, type: 'investigation' };
}

/**
 * Link an existing inquiry to an existing focus.
 *
 * @param inquiryId - The ID of the inquiry to link
 * @param focusId - The ID of the target focus
 */
export async function linkInquiryToFocus(inquiryId: string, focusId: string): Promise<void> {
  await focusStore.linkInquiry(focusId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, focusId);
}

/**
 * Unlink an inquiry from its focus.
 *
 * @param inquiryId - The ID of the inquiry to unlink
 */
export async function unlinkInquiry(inquiryId: string): Promise<void> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return;

  await focusStore.unlinkInquiry(inquiry.workspaceId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, null);
}

/**
 * Check if an inquiry is linked to a focus.
 */
export function isInquiryLinked(inquiryId: string): boolean {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  return !!inquiry?.workspaceId;
}

/**
 * Get the linked focus for an inquiry (if any).
 */
export function getLinkedFocus(inquiryId: string) {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return undefined;
  return focusStore.get(inquiry.workspaceId);
}
```

## Step 2: Update Sidebar.svelte

Open `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte`.

### Replace imports

Find:
```typescript
  import { inquiryStore } from '../../stores/inquiries.svelte';
  import { workspaceStore } from '../../stores/workspaces.svelte';
  import type { Inquiry } from '../../types/inquiry';
  import type { Workspace } from '../../types/workspace';
```

Replace with:
```typescript
  import { inquiryStore } from '../../stores/inquiries.svelte';
  import { focusStore } from '../../stores/focuses.svelte';
  import type { Inquiry } from '../../types/inquiry';
  import type { Focus, FocusType } from '../../types/focus';
```

### Replace workspace-derived state

Find:
```typescript
  // Get workspaces from the store
  let researchWorkspaces = $derived(workspaceStore.getByType('research'));
  let investigationWorkspaces = $derived(workspaceStore.getByType('investigation'));
```

Replace with:
```typescript
  // Get focuses from the store
  let researchFocuses = $derived(focusStore.focuses.filter(f => f.type === 'research'));
  let investigationFocuses = $derived(focusStore.focuses.filter(f => f.type === 'investigation'));
```

### Replace getWorkspaceType function

Find:
```typescript
  // Get the workspace type for display in linked badge
  function getWorkspaceType(workspaceId: string): 'research' | 'investigation' | undefined {
    const ws = workspaceStore.get(workspaceId);
    return ws?.type;
  }
```

Replace with:
```typescript
  // Get the focus type for display in linked badge
  function getFocusType(focusId: string): FocusType | undefined {
    const focus = focusStore.get(focusId);
    return focus?.type;
  }
```

### Update the inquiry linked badge (in template)

Find:
```svelte
                  {#if inquiry.workspaceId}
                    <span
                      class="nav-item-linked"
                      class:linked-research={getWorkspaceType(inquiry.workspaceId) === 'research'}
                      class:linked-investigation={getWorkspaceType(inquiry.workspaceId) === 'investigation'}
                      title="Linked to workspace"
                    >
                      {getWorkspaceType(inquiry.workspaceId) === 'research' ? 'R' : 'I'}
                    </span>
                  {/if}
```

Replace with:
```svelte
                  {#if inquiry.workspaceId}
                    <span
                      class="nav-item-linked"
                      class:linked-research={getFocusType(inquiry.workspaceId) === 'research'}
                      class:linked-investigation={getFocusType(inquiry.workspaceId) === 'investigation'}
                      title="Linked to focus"
                    >
                      {getFocusType(inquiry.workspaceId) === 'research' ? 'R' : 'I'}
                    </span>
                  {/if}
```

### Replace Research section

Find:
```svelte
    <!-- RESEARCH section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => researchExpanded = !researchExpanded}>
        <span class="section-title">Research</span>
        <svg class="section-chevron" class:rotated={!researchExpanded} width="12" height="12" viewBox="0 0 12 12" fill="currentColor">
          <path d="M4 2l4 4-4 4V2z"/>
        </svg>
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
              {#if ws.knowledgeGraph.claims.length > 0}
                <span class="nav-item-meta">{ws.knowledgeGraph.claims.length} claims</span>
              {/if}
            </button>
          {/each}
        {/if}
      {/if}
    </section>
```

Replace with:
```svelte
    <!-- RESEARCH section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => researchExpanded = !researchExpanded}>
        <span class="section-title">Research</span>
        <svg class="section-chevron" class:rotated={!researchExpanded} width="12" height="12" viewBox="0 0 12 12" fill="currentColor">
          <path d="M4 2l4 4-4 4V2z"/>
        </svg>
      </button>
      {#if researchExpanded}
        {#if researchFocuses.length === 0}
          <p class="section-empty">Your research focuses will show up here</p>
        {:else}
          {#each researchFocuses as focus}
            <button
              class="nav-item"
              class:selected={selectedId === focus.id}
              onclick={() => onSelect(focus.id, 'research')}
            >
              <span class="nav-item-title">{focus.title}</span>
            </button>
          {/each}
        {/if}
      {/if}
    </section>
```

### Replace Investigations section

Find:
```svelte
    <!-- INVESTIGATIONS section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => investigationsExpanded = !investigationsExpanded}>
        <span class="section-title">Investigations</span>
        <svg class="section-chevron" class:rotated={!investigationsExpanded} width="12" height="12" viewBox="0 0 12 12" fill="currentColor">
          <path d="M4 2l4 4-4 4V2z"/>
        </svg>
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
              {#if ws.researcherEngineStatus === 'active'}
                <span class="nav-item-status active" title="Engine active"></span>
              {:else if ws.researcherEngineStatus === 'paused'}
                <span class="nav-item-status paused" title="Engine paused"></span>
              {:else if ws.researcherEngineStatus === 'complete'}
                <span class="nav-item-status complete" title="Complete"></span>
              {/if}
              <span class="nav-item-title">{ws.title}</span>
            </button>
          {/each}
        {/if}
      {/if}
    </section>
```

Replace with:
```svelte
    <!-- INVESTIGATIONS section -->
    <section class="sidebar-section">
      <button class="section-header" onclick={() => investigationsExpanded = !investigationsExpanded}>
        <span class="section-title">Investigations</span>
        <svg class="section-chevron" class:rotated={!investigationsExpanded} width="12" height="12" viewBox="0 0 12 12" fill="currentColor">
          <path d="M4 2l4 4-4 4V2z"/>
        </svg>
      </button>
      {#if investigationsExpanded}
        {#if investigationFocuses.length === 0}
          <p class="section-empty">Your investigations will show up here</p>
        {:else}
          {#each investigationFocuses as focus}
            <button
              class="nav-item"
              class:selected={selectedId === focus.id}
              onclick={() => onSelect(focus.id, 'investigation')}
            >
              {#if focus.engine_status === 'active'}
                <span class="nav-item-status active" title="Engine active"></span>
              {:else if focus.engine_status === 'paused'}
                <span class="nav-item-status paused" title="Engine paused"></span>
              {:else if focus.engine_status === 'complete'}
                <span class="nav-item-status complete" title="Complete"></span>
              {/if}
              <span class="nav-item-title">{focus.title}</span>
            </button>
          {/each}
        {/if}
      {/if}
    </section>
```

## Step 3: Update InvestigationWorkspace.svelte routing

Open `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`.

### Add focus store loading to onMount

Find the `onMount` block:
```typescript
  onMount(async () => {
    if (!inquiryStore._loaded) {
      await inquiryStore.loadFromServer();
    }
```

Replace with:
```typescript
  onMount(async () => {
    if (!inquiryStore._loaded) {
      await inquiryStore.loadFromServer();
    }
    if (!focusStore._loaded) {
      await focusStore.loadFromServer();
    }
```

### Add focus store import

After the existing store imports, add:
```typescript
  import { focusStore } from '../stores/focuses.svelte';
```

### Update the research view rendering

Find:
```svelte
    {:else if selectedType === 'research' && selectedId}
      <ResearchWorkspaceView workspaceId={selectedId} />
```

Replace with:
```svelte
    {:else if selectedType === 'research' && selectedId}
      <ResearchWorkspaceView focusId={selectedId} />
```

## What NOT to Do

- Do NOT remove the `inquiryStore.setWorkspaceId()` call — the `workspaceId` field on inquiries is reused to store `focusId` (backward compatible field name)
- Do NOT remove the `escalateToInvestigation` function — it is used by the investigation escalation flow
- Do NOT remove the old `workspaceStore` import from files that don't need it anymore (like escalate.ts) — let it be deleted naturally
- Do NOT change the `onSelect` callback signature in Sidebar — it still uses `'inquiry' | 'research' | 'investigation'` for the type parameter
- Do NOT remove the `Workspace` type from the codebase — other components may still reference it
- Do NOT change the `selectedType` values — keep `'research'` and `'investigation'` as-is
- Do NOT remove the CSS styles from Sidebar — they still apply to the Focus items

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity/crates/desktop/ui

# Check escalate.ts uses focusStore, not workspaceStore
grep "focusStore" src/lib/actions/escalate.ts
! grep -q "workspaceStore" src/lib/actions/escalate.ts && echo "GOOD: no workspaceStore in escalate"

# Check Sidebar uses focusStore
grep "focusStore" src/lib/components/investigation/Sidebar.svelte
! grep -q "workspaceStore" src/lib/components/investigation/Sidebar.svelte && echo "GOOD: no workspaceStore in Sidebar"

# Check InvestigationWorkspace passes focusId
grep "focusId" src/lib/components/InvestigationWorkspace.svelte

# Check InvestigationWorkspace loads focusStore
grep "focusStore.loadFromServer" src/lib/components/InvestigationWorkspace.svelte

# Type check
npx svelte-check --tsconfig ./tsconfig.json 2>&1 | tail -5
```
