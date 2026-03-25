# Fix or remove investigation workspace stub

## Target File

`crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`

## What To Do

1. Find the rendering block around lines 466-470 that shows the placeholder:
```svelte
{:else}
  <div class="placeholder">
    <p>Investigation workspace view coming soon</p>
  </div>
```

2. Replace the placeholder with the existing `InvestigationWorkspaceView` component. It's already implemented at `crates/desktop/ui/src/lib/components/workspace/InvestigationWorkspaceView.svelte`.

3. Add the import at the top of the `<script>` block:
```svelte
import InvestigationWorkspaceView from './workspace/InvestigationWorkspaceView.svelte';
```

4. Replace the placeholder block with:
```svelte
{:else}
  <InvestigationWorkspaceView workspaceId={selectedId} />
```

5. Check `InvestigationWorkspaceView.svelte` props to confirm it accepts `workspaceId` as a prop. If it takes different props (like a full workspace object), adjust accordingly by looking up the workspace from the workspaces store.

## What NOT To Do

- Do NOT modify `InvestigationWorkspaceView.svelte` itself — it's already implemented
- Do NOT change how `selectedType` is determined
- Do NOT touch the inquiry or research rendering branches
- Do NOT add new state variables unless needed for the workspace lookup

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
