# jabi.7 — Wire InvestigationFocusView into routing

## Summary

Connect the new InvestigationFocusView to the existing routing and escalation flow. Replace the investigation placeholder in InvestigationWorkspace, update `escalateToInvestigation` to create a Focus, and add lifecycle indicators to the Sidebar.

## Target Files

- Modify `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`
- Modify `crates/desktop/ui/src/lib/actions/escalate.ts`
- Modify `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte`

## Reference

- Read `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` for routing: lines 496-503 show the placeholder for `selectedType === 'investigation'`
- Read `crates/desktop/ui/src/lib/actions/escalate.ts` for `escalateToInvestigation` function
- Read `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte` for the sidebar item rendering

## What To Do

### Step 1: Replace investigation placeholder in InvestigationWorkspace.svelte

At the top of the `<script>` block, add the import:

```typescript
import InvestigationFocusView from './focus/InvestigationFocusView.svelte';
```

Find this block (around line 497):
```svelte
    {:else if selectedType === 'investigation'}
      <div class="placeholder">
        <h2>Investigation Workspace</h2>
        <p>Investigation workspace view coming soon</p>
      </div>
```

Replace with:
```svelte
    {:else if selectedType === 'investigation' && selectedId}
      <InvestigationFocusView focusId={selectedId} />
```

## Step 2: Update escalateToInvestigation in escalate.ts

The current `escalateToInvestigation` creates a workspace and starts the engine. Update it to also create a Focus (type: 'investigation') via the API.

Find:
```typescript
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
    const result = await startInvestigation(focus, 'investigation');
    console.log('[Investigation] Engine started:', result.investigationId);
    // Mark the engine as active in the workspace
    workspaceStore.setEngineStatus(workspaceId, 'active');
  } catch (e) {
    console.error('Failed to start researcher engine:', e);
    // Don't fail the escalation -- workspace was created, engine can be started later
    // Set status to paused so user can retry
    workspaceStore.setEngineStatus(workspaceId, 'paused');
  }

  return { workspaceId, type: 'investigation' };
}
```

Replace with:
```typescript
export async function escalateToInvestigation(inquiryId: string): Promise<EscalationResult> {
  const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
  if (!inquiry) throw new Error(`Inquiry ${inquiryId} not found`);

  const title = deriveTitle(inquiry);
  const focus = deriveFocus(inquiry);

  // 1. Create a Focus (type: 'investigation') via API
  let focusId: string;
  try {
    const res = await fetch('/api/focuses', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        type: 'investigation',
        title,
        focus_statement: focus,
      }),
    });
    if (!res.ok) throw new Error(`Failed to create focus: ${res.status}`);
    const data = await res.json();
    focusId = data.id;
  } catch (e) {
    console.error('Failed to create focus:', e);
    // Fallback: use workspace store for local-only
    focusId = workspaceStore.create(title, focus, 'investigation', inquiryId);
    inquiryStore.setWorkspaceId(inquiryId, focusId);
    return { workspaceId: focusId, type: 'investigation' };
  }

  // 2. Create local workspace for UI state
  const workspaceId = workspaceStore.create(title, focus, 'investigation', inquiryId);

  // 3. Link inquiry to workspace (bidirectional)
  inquiryStore.setWorkspaceId(inquiryId, workspaceId);

  // 4. Start the Researcher Engine on the backend (using focusId)
  try {
    const result = await startInvestigation(focus, 'investigation');
    console.log('[Investigation] Engine started:', result.investigationId);
    workspaceStore.setEngineStatus(workspaceId, 'active');
  } catch (e) {
    console.error('Failed to start researcher engine:', e);
    workspaceStore.setEngineStatus(workspaceId, 'paused');
  }

  return { workspaceId: focusId, type: 'investigation' };
}
```

**Note**: The `POST /api/focuses` endpoint should already exist from Phase 2 (8zj3). If it does not, the implementer should create it or use the fallback path. Check `engine/src/api/focus.py`.

## Step 3: Update Sidebar to show investigation lifecycle indicators

In `crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte`, add lifecycle status indicators next to investigation items.

Add the import:
```typescript
import LifecycleStatusBadge from '../focus/LifecycleStatusBadge.svelte';
```

In the sidebar item rendering, for items with `type === 'investigation'`, add the badge. Find the existing sidebar item template (it likely has an `{#each}` loop over items) and add:

```svelte
{#if item.type === 'investigation'}
  <LifecycleStatusBadge status={item.engineStatus || 'dormant'} />
{/if}
```

The exact insertion point depends on the Sidebar structure. Look for where the item title/label is rendered and add the badge inline after it.

Also, the Sidebar's `onSelect` callback should pass the type. Ensure investigation items call:
```typescript
onSelect(item.id, 'investigation')
```

## What NOT to Do

- Do NOT remove the Research workspace routing (`selectedType === 'research'`) — it stays
- Do NOT remove the old `InvestigationWorkspaceView.svelte` — it stays as reference/dead code
- Do NOT add a new router — use the existing routing in InvestigationWorkspace.svelte
- Do NOT create the Focus API endpoint here — it should exist from Phase 2. If it doesn't, add a TODO comment
- Do NOT change the `handleSelect` function signature — it already accepts `(id, type)`
- Do NOT import `InvestigationWorkspaceView` (the old dead code) — import the new `InvestigationFocusView`

## Verification

```bash
cd /home/nishantg/Projects/MCPL/Veracity
# Check routing
grep "InvestigationFocusView" crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte
# Should NOT have the placeholder anymore
! grep "Investigation workspace view coming soon" crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte && echo "OK: placeholder removed"
# Check escalate
grep "focuses" crates/desktop/ui/src/lib/actions/escalate.ts
grep "POST.*focuses" crates/desktop/ui/src/lib/actions/escalate.ts
# Check sidebar
grep "LifecycleStatusBadge" crates/desktop/ui/src/lib/components/investigation/Sidebar.svelte
```
