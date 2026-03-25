# Fix escalation flow visibility and navigation

## Target File

`crates/desktop/ui/src/lib/components/investigation/InquiryView.svelte`

## What To Do

1. Find the escalation handlers `handleResearchThis()` (lines 41-52) and `handleInvestigateThis()` (lines 55-66).

2. These functions call `escalateToResearch()` / `escalateToInvestigation()` from `../actions/escalate`, set an `isEscalating` flag, and call `onNavigate()`.

3. The problem: after escalation, the user stays on the same inquiry view. There's no confirmation or visible feedback that anything happened.

4. Add a brief success toast/banner after escalation completes. After the `onNavigate?.()` call succeeds, show a temporary message:

```svelte
let escalationMessage = $state('');

// In handleResearchThis, after onNavigate:
escalationMessage = 'Research workspace created. Check the sidebar.';
setTimeout(() => escalationMessage = '', 4000);

// In handleInvestigateThis, after onNavigate:
escalationMessage = 'Investigation launched. Check the sidebar.';
setTimeout(() => escalationMessage = '', 4000);
```

5. Render the message above the input area when present:
```svelte
{#if escalationMessage}
  <div class="escalation-toast">
    {escalationMessage}
  </div>
{/if}
```

6. Style the toast:
```css
.escalation-toast {
  text-align: center;
  padding: 8px 16px;
  font-size: 13px;
  color: var(--accent-primary);
  background: rgba(var(--accent-primary-rgb), 0.1);
  border-radius: 6px;
  margin-bottom: 8px;
}
```

## What NOT To Do

- Do NOT change the escalation logic in `escalate.ts`
- Do NOT auto-navigate away from the inquiry (the sidebar navigation handles that)
- Do NOT modify the "Research This" / "Investigate This" button positions
- Do NOT add a confirmation dialog — keep it frictionless

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
