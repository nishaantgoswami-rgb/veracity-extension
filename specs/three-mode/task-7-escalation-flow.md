# Task 7: Escalation Flow -- Inquiry to Research / Investigation

## Overview

This is the critical UX flow where a user promotes a simple inquiry into a structured Research workspace or a living Investigation workspace. It is the gateway between the three modes. After receiving an inquiry response, the user sees action buttons to "Research this" or "Investigate this", which create a workspace, associate the inquiry, and navigate to the new workspace view.

## Dependencies

- Task 1 (rename to inquiries -- `workspaceId` field on Inquiry)
- Task 2 (inquiry fast path -- the inquiry chat response that shows escalation buttons)
- Task 3 (sidebar redesign -- navigation to workspace sections)
- Task 4 (workspace data model -- `WorkspaceStore` CRUD)
- Task 5 (research pipeline -- runs on escalation to Research)
- Task 6 (researcher engine -- starts on escalation to Investigation)

This task is the final integration piece. It ties everything together.

## UX Flow

### Flow 1: Escalate to Research

```
1. User asks a question in an inquiry
2. Inquiry fast path returns a chat response
3. Below the response, two buttons appear:
   [Research this]  [Investigate this]
4. User clicks "Research this"
5. System:
   a. Creates a Research workspace with title derived from the inquiry
   b. Sets inquiry.workspaceId to the new workspace ID
   c. Adds inquiry ID to workspace.inquiryIds
   d. Navigates sidebar to Research section, selects new workspace
   e. Main content area switches to ResearchWorkspaceView
   f. Runs initial research pipeline (task 5) on the inquiry's topic
   g. Results populate the workspace's knowledge graph
```

### Flow 2: Escalate to Investigation

```
1-3. Same as above
4. User clicks "Investigate this"
5. System:
   a. Creates an Investigation workspace with title derived from the inquiry
   b. Sets inquiry.workspaceId to the new workspace ID
   c. Adds inquiry ID to workspace.inquiryIds
   d. Navigates sidebar to Investigations section, selects new workspace
   e. Main content area switches to InvestigationWorkspaceView
   f. Runs initial research pipeline (task 5) to seed the KG
   g. Starts the Researcher Engine (task 6) immediately
   h. Shows organism visualization + activity feed
```

### Flow 3: Link existing inquiry to workspace

```
1. User is in an inquiry chat that already has responses
2. User sees "Link to workspace" option (in inquiry header or context menu)
3. A dropdown shows existing Research and Investigation workspaces
4. User selects a workspace
5. System:
   a. Sets inquiry.workspaceId to the selected workspace ID
   b. Adds inquiry ID to workspace.inquiryIds
   c. Optionally: feeds the inquiry's findings into the workspace KG
```

## Frontend Changes

### 1. Escalation buttons in inquiry chat response

**File to modify:** `crates/desktop/ui/src/lib/components/investigation/InquiryChatResponse.svelte` (created in task 2)

After the chat response text and sources, add escalation buttons:

```svelte
<script lang="ts">
  // ...existing props...
  let {
    message,
    onResearchThis,
    onInvestigateThis,
  }: {
    message: InquiryChatMessage;
    onResearchThis?: () => void;
    onInvestigateThis?: () => void;
  } = $props();

  // Only show buttons when the message is complete (not streaming)
  let showEscalation = $derived(!message.isStreaming && message.text.length > 0);
</script>

<!-- ...existing response rendering... -->

{#if showEscalation}
  <div class="escalation-bar">
    <span class="escalation-label">Go deeper</span>
    <button class="escalation-btn escalation-btn--research" onclick={onResearchThis}>
      <svg><!-- beaker/research icon --></svg>
      Research this
    </button>
    <button class="escalation-btn escalation-btn--investigate" onclick={onInvestigateThis}>
      <svg><!-- microscope/investigation icon --></svg>
      Investigate this
    </button>
  </div>
{/if}
```

CSS:
```css
.escalation-bar {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 12px;
  padding-top: 12px;
  border-top: 1px solid var(--glass-border);
}

.escalation-label {
  font-size: 11px;
  color: var(--text-muted);
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin-right: 4px;
}

.escalation-btn {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 6px 14px;
  font-size: 12px;
  font-weight: 500;
  border-radius: 6px;
  border: 1px solid var(--glass-border);
  background: var(--bg-tertiary);
  color: var(--text-primary);
  cursor: pointer;
  transition: all 0.15s ease;
}

.escalation-btn:hover {
  border-color: var(--accent-primary);
}

.escalation-btn--research:hover {
  background: color-mix(in srgb, var(--accent-primary) 12%, transparent);
  border-color: var(--accent-primary);
  color: var(--accent-primary);
}

.escalation-btn--investigate:hover {
  background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
  border-color: var(--accent-warning);
  color: var(--accent-warning);
}

.escalation-btn svg {
  width: 14px;
  height: 14px;
}
```

### 2. Escalation orchestration

**File to create:** `crates/desktop/ui/src/lib/actions/escalate.ts`

This module contains the orchestration logic for escalation. It coordinates between stores, API calls, and navigation.

```typescript
import { inquiryStore } from '../stores/inquiries.svelte';
import { workspaceStore } from '../stores/workspaces.svelte';
import { streamResearch } from '../api/research';
import { startEngine } from '../api/researcher-engine';
import type { Inquiry } from '../types/inquiry';
import type { WorkspaceType } from '../types/workspace';

export interface EscalationResult {
  workspaceId: string;
  type: WorkspaceType;
}

/**
 * Derive a workspace title from an inquiry's conversation.
 */
function deriveTitle(inquiry: Inquiry): string {
  // Use the first user message as the title (truncated)
  const firstQuery = inquiry.messages.find(m => m.kind === 'query');
  if (firstQuery && firstQuery.kind === 'query') {
    const text = firstQuery.query;
    return text.length > 60 ? text.slice(0, 57) + '...' : text;
  }
  return inquiry.title || 'Untitled Research';
}

/**
 * Derive the research focus from an inquiry's conversation.
 */
function deriveFocus(inquiry: Inquiry): string {
  // Combine query and response context for a richer focus
  const queries = inquiry.messages
    .filter(m => m.kind === 'query')
    .map(m => m.kind === 'query' ? m.query : '')
    .join('; ');
  return queries || inquiry.title;
}

/**
 * Escalate an inquiry to a Research workspace.
 * Returns the new workspace ID.
 */
export async function escalateToResearch(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focus = deriveFocus(inquiry);

  // 1. Create workspace
  const workspaceId = workspaceStore.create(title, focus, 'research', inquiryId);

  // 2. Link inquiry to workspace (bidirectional)
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);

  // 3. Run initial research pipeline (async, non-blocking)
  // The caller should set up stream callbacks to update the workspace
  // This function just returns the workspace ID for navigation

  return { workspaceId, type: 'research' };
}

/**
 * Escalate an inquiry to an Investigation workspace.
 * Returns the new workspace ID.
 */
export async function escalateToInvestigation(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focus = deriveFocus(inquiry);

  // 1. Create workspace (investigation type -- sets engineStatus to 'active')
  const workspaceId = workspaceStore.create(title, focus, 'investigation', inquiryId);

  // 2. Link inquiry to workspace (bidirectional)
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);

  // 3. Start the Researcher Engine on the backend
  try {
    await startEngine(workspaceId);
  } catch (e) {
    console.error('Failed to start researcher engine:', e);
    // Don't fail the escalation -- workspace was created, engine can be started later
  }

  return { workspaceId, type: 'investigation' };
}

/**
 * Link an existing inquiry to an existing workspace.
 */
export function linkInquiryToWorkspace(inquiryId: string, workspaceId: string): void {
  // Bidirectional link
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);
  workspaceStore.addInquiry(workspaceId, inquiryId);
}

/**
 * Unlink an inquiry from its workspace.
 */
export function unlinkInquiry(inquiryId: string): void {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry?.workspaceId) return;

  workspaceStore.removeInquiry(inquiry.workspaceId, inquiryId);
  inquiryStore.setWorkspaceId(inquiryId, null);
}
```

### 3. Wire escalation in InquiryView

**File to modify:** `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte` (after task 1 rename)

The InquiryView renders the chat messages. When an `InquiryChatResponse` is shown, it needs to pass the escalation handlers:

```svelte
<script lang="ts">
  import { escalateToResearch, escalateToInvestigation } from '../../actions/escalate';

  // Prop for navigation callback (passed from parent InvestigationWorkspace)
  let { inquiryId, onNavigate }: {
    inquiryId: string;
    onNavigate: (id: string, type: 'inquiry' | 'research' | 'investigation') => void;
  } = $props();

  async function handleResearchThis() {
    if (!inquiryId) return;
    const result = await escalateToResearch(inquiryId);
    // Navigate to the new workspace
    onNavigate(result.workspaceId, 'research');
    // TODO: Start research pipeline stream and update workspace
  }

  async function handleInvestigateThis() {
    if (!inquiryId) return;
    const result = await escalateToInvestigation(inquiryId);
    // Navigate to the new workspace
    onNavigate(result.workspaceId, 'investigation');
  }
</script>

<!-- In the message rendering loop -->
{#each inquiry.messages as message}
  {#if message.kind === 'chat'}
    <InquiryChatResponse
      {message}
      onResearchThis={handleResearchThis}
      onInvestigateThis={handleInvestigateThis}
    />
  {/if}
  <!-- ...other message types... -->
{/each}
```

### 4. Wire navigation in InvestigationWorkspace

**File to modify:** `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

The parent workspace component handles navigation between inquiries and workspaces:

```svelte
<script lang="ts">
  let selectedId = $state<string | null>(null);
  let selectedType = $state<'inquiry' | 'research' | 'investigation'>('inquiry');

  function handleNavigate(id: string, type: 'inquiry' | 'research' | 'investigation') {
    selectedId = id;
    selectedType = type;
  }
</script>

<div class="workspace-layout">
  <Sidebar
    {selectedId}
    onSelect={handleNavigate}
    onNewInquiry={handleNewInquiry}
  />

  <main class="workspace-main">
    {#if selectedType === 'inquiry' && selectedId}
      <InquiryView
        inquiryId={selectedId}
        onNavigate={handleNavigate}
      />
    {:else if selectedType === 'research' && selectedId}
      <ResearchWorkspaceView workspaceId={selectedId} />
    {:else if selectedType === 'investigation' && selectedId}
      <InvestigationWorkspaceView workspaceId={selectedId} />
    {:else}
      <!-- Empty state: "Ask a question to get started" -->
      <div class="empty-state">
        <p>Ask a question to get started</p>
      </div>
    {/if}
  </main>
</div>
```

### 5. Link to workspace feature

**File to create:** `crates/desktop/ui/src/lib/components/investigation/LinkToWorkspaceMenu.svelte`

A dropdown/popover component that shows when the user wants to link an inquiry to an existing workspace.

```svelte
<script lang="ts">
  import { workspaceStore } from '../../stores/workspaces.svelte';
  import { linkInquiryToWorkspace } from '../../actions/escalate';

  let { inquiryId, onClose }: { inquiryId: string; onClose: () => void } = $props();

  let workspaces = $derived([
    ...workspaceStore.getByType('research'),
    ...workspaceStore.getByType('investigation'),
  ].sort((a, b) => b.updatedAt - a.updatedAt));

  function handleSelect(workspaceId: string) {
    linkInquiryToWorkspace(inquiryId, workspaceId);
    onClose();
  }
</script>

<div class="link-menu">
  <div class="link-menu-header">
    <span>Link to workspace</span>
    <button class="link-menu-close" onclick={onClose}>x</button>
  </div>
  {#if workspaces.length === 0}
    <p class="link-menu-empty">No workspaces yet. Create one by clicking "Research this" or "Investigate this".</p>
  {:else}
    <ul class="link-menu-list">
      {#each workspaces as ws}
        <li>
          <button class="link-menu-item" onclick={() => handleSelect(ws.id)}>
            <span class="link-menu-type" class:research={ws.type === 'research'} class:investigation={ws.type === 'investigation'}>
              {ws.type === 'research' ? 'R' : 'I'}
            </span>
            <span class="link-menu-title">{ws.title}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
```

CSS:
```css
.link-menu {
  position: absolute;
  right: 0;
  top: 100%;
  width: 280px;
  background: var(--bg-secondary);
  border: 1px solid var(--glass-border);
  border-radius: 8px;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3);
  z-index: 100;
  overflow: hidden;
}

.link-menu-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 12px;
  font-size: 12px;
  font-weight: 600;
  color: var(--text-secondary);
  border-bottom: 1px solid var(--glass-border);
}

.link-menu-list {
  list-style: none;
  margin: 0;
  padding: 4px 0;
  max-height: 240px;
  overflow-y: auto;
}

.link-menu-item {
  display: flex;
  align-items: center;
  gap: 8px;
  width: 100%;
  padding: 8px 12px;
  background: none;
  border: none;
  cursor: pointer;
  text-align: left;
  color: var(--text-primary);
  font-size: 13px;
}

.link-menu-item:hover {
  background: var(--bg-hover);
}

.link-menu-type {
  width: 20px;
  height: 20px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  font-size: 10px;
  font-weight: 700;
  flex-shrink: 0;
}

.link-menu-type.research {
  background: color-mix(in srgb, var(--accent-primary) 15%, transparent);
  color: var(--accent-primary);
}

.link-menu-type.investigation {
  background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
  color: var(--accent-warning);
}

.link-menu-title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.link-menu-empty {
  padding: 12px;
  font-size: 12px;
  color: var(--text-muted);
}
```

### 6. Workspace badge on linked inquiries

When an inquiry is linked to a workspace, show a small badge in the sidebar and in the inquiry header:

In the sidebar nav item (modify `Sidebar.svelte` from task 3):
```svelte
{#each group.items as inquiry}
  <button class="nav-item" ...>
    <span class="nav-item-title">{inquiry.title}</span>
    {#if inquiry.workspaceId}
      <span class="nav-item-linked" title="Linked to workspace">
        <!-- link icon -->
      </span>
    {/if}
  </button>
{/each}
```

## Post-Escalation: Research Pipeline Trigger

After escalation to Research, the system should automatically run the research pipeline (task 5) on the inquiry's topic. This happens in the `ResearchWorkspaceView` component when it detects a newly created workspace:

```svelte
<script lang="ts">
  import { streamResearch } from '../../api/research';
  import { workspaceStore } from '../../stores/workspaces.svelte';

  let { workspaceId }: { workspaceId: string } = $props();
  let workspace = $derived(workspaceStore.get(workspaceId));

  // Auto-start research if workspace is new (no claims yet)
  $effect(() => {
    if (workspace && workspace.knowledgeGraph.claims.length === 0 && workspace.focus) {
      runInitialResearch();
    }
  });

  async function runInitialResearch() {
    if (!workspace) return;
    const { abort, done } = streamResearch(
      workspace.focus,
      workspaceId,
      workspace.knowledgeGraph.claims,
      {
        onComplete: (data) => {
          workspaceStore.updateKnowledgeGraph(workspaceId, data);
        },
        // ...other callbacks for UI updates
      },
    );
    // Store abort function for cleanup
  }
</script>
```

## Post-Escalation: Researcher Engine Start

After escalation to Investigation, the engine start call happens in `escalateToInvestigation()` (see escalate.ts above). The `InvestigationWorkspaceView` component connects to the engine's SSE stream on mount:

```svelte
<script lang="ts">
  import { streamEngine } from '../../api/researcher-engine';
  import { workspaceStore } from '../../stores/workspaces.svelte';

  let { workspaceId }: { workspaceId: string } = $props();
  let activities = $state<Array<{ts: number, event: string, message: string}>>([]);

  $effect(() => {
    const { abort, done } = streamEngine(workspaceId, {
      onCycleStart: (cycle) => {
        activities = [...activities, {
          ts: Date.now() / 1000,
          event: 'cycle_start',
          message: `Starting research cycle ${cycle}`,
        }];
      },
      onGapsIdentified: (data) => {
        activities = [...activities, {
          ts: Date.now() / 1000,
          event: 'gaps_identified',
          message: `Found ${data.gaps.length} gaps to research`,
        }];
      },
      onGraphUpdated: (data) => {
        workspaceStore.updateKnowledgeGraph(workspaceId, data.knowledge_graph);
        workspaceStore.updateWorkingModel(workspaceId, data.working_model);
      },
      // ...other callbacks
    });

    return () => abort();  // Cleanup on unmount
  });
</script>
```

## State Transitions

### Inquiry state

```
[New Inquiry] --> user asks question --> [Inquiry with response]
                                              |
                                    +---------+---------+
                                    |                   |
                              [Research this]    [Investigate this]
                                    |                   |
                                    v                   v
                           [Linked to Research]  [Linked to Investigation]
```

### Workspace creation from inquiry

```
escalateToResearch(inquiryId):
  1. workspaceStore.create(title, focus, 'research', inquiryId) --> workspaceId
  2. inquiryStore.setWorkspaceId(inquiryId, workspaceId)
  3. navigate('research', workspaceId)
  4. ResearchWorkspaceView auto-starts research pipeline

escalateToInvestigation(inquiryId):
  1. workspaceStore.create(title, focus, 'investigation', inquiryId) --> workspaceId
  2. inquiryStore.setWorkspaceId(inquiryId, workspaceId)
  3. startEngine(workspaceId) via API
  4. navigate('investigation', workspaceId)
  5. InvestigationWorkspaceView connects to engine stream
```

## Edge Cases

1. **Double-click prevention**: Disable escalation buttons after first click, re-enable on error
2. **Already linked**: If inquiry already has a `workspaceId`, show "View workspace" instead of escalation buttons
3. **Engine start failure**: If `startEngine()` fails, still navigate to workspace. Show error banner with "Retry starting engine" button.
4. **Multiple inquiries same workspace**: A workspace can have multiple linked inquiries. The "Link to workspace" flow handles this.
5. **Workspace deleted**: If a workspace is deleted, null out `workspaceId` on all linked inquiries.

## Important Notes

- The `escalate.ts` module is a pure action layer -- it coordinates stores and API calls but does not own any UI state. Components call these functions and handle navigation via callbacks.
- Navigation is prop-driven: `InquiryView` receives an `onNavigate` callback from the parent `InvestigationWorkspace`, which updates `selectedId` and `selectedType`.
- The research pipeline (task 5) and engine (task 6) are started AFTER workspace creation. Workspace creation itself is instant (just a store mutation).
- The "Link to workspace" feature is optional/stretch -- implement it if time allows, otherwise defer. The core flow is escalation from inquiry response buttons.

## Files Summary

| Action | File |
|---|---|
| Create | `crates/desktop/ui/src/lib/actions/escalate.ts` |
| Create | `crates/desktop/ui/src/lib/components/investigation/LinkToWorkspaceMenu.svelte` |
| Modify | `crates/desktop/ui/src/lib/components/investigation/InquiryChatResponse.svelte` (add escalation buttons) |
| Modify | `crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte` (wire escalation handlers) |
| Modify | `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` (wire navigation routing) |
| Modify | `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte` (show linked badge) |

## Acceptance Criteria

1. "Research this" button appears below inquiry chat responses (not during streaming)
2. "Investigate this" button appears below inquiry chat responses
3. Clicking "Research this" creates a Research workspace, links the inquiry, navigates to workspace view
4. Clicking "Investigate this" creates an Investigation workspace, links the inquiry, starts engine, navigates to workspace view
5. Inquiry's `workspaceId` is set after escalation
6. Workspace's `inquiryIds` includes the source inquiry
7. Initial research pipeline runs automatically on new Research workspace
8. Researcher Engine starts automatically on new Investigation workspace
9. If inquiry is already linked to a workspace, show "View workspace" instead of escalation buttons
10. "Link to workspace" dropdown shows existing workspaces and creates bidirectional link
11. Navigation between inquiry and workspace views works smoothly via sidebar
12. Build passes
