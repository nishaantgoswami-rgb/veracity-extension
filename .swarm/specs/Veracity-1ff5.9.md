# Fix abort cleanup and empty result states

## Target Files

- `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte`
- `crates/desktop/ui/src/lib/components/investigation/ResultMessage.svelte`

## What To Do

### Part 1: Abort cleanup (InvestigationWorkspace.svelte)

1. Find `handleAbort()` (around lines 377-388). It calls the abort function and adds an error message.

2. After aborting, the progress card stays in the message list showing "INVESTIGATING" with a frozen state. The error message appears below it.

3. Update the abort handler to also update the progress message to show "Aborted" state:
```typescript
function handleAbort() {
  if (!selectedId) return;
  const abort = activeAborts.get(selectedId);
  if (abort) abort();
  activeAborts.delete(selectedId);

  // Mark progress as aborted instead of leaving it frozen
  if (activeInquiry?.activeInvestigationId) {
    inquiryStore.updateProgressMessage(selectedId, activeInquiry.activeInvestigationId, {
      phase: 'aborted',
    });
  }

  inquiryStore.setActiveInvestigation(selectedId, null);
  inquiryStore.addMessage(selectedId, {
    kind: 'error',
    id: 'err_' + Date.now(),
    message: 'Investigation aborted.',
    ts: Date.now(),
  });
}
```

4. In InlineProgress.svelte, find the status badge (line ~142) and add handling for `phase === 'aborted'`:
```svelte
{#if message.phase === 'aborted'}
  <span class="status-badge aborted">ABORTED</span>
{:else if isSynthesizing}
  ...
```

### Part 2: Empty result states (ResultMessage.svelte)

1. Find each accordion section that renders claims, sources, narratives, timeline.

2. For each section, find where it checks if the array is empty (e.g., `result.claims.length === 0`). If no check exists, add one.

3. When a section is empty, show a message instead of blank space:
```svelte
{#if result.claims && result.claims.length > 0}
  <ClaimsPanel claims={result.claims} />
{:else}
  <p class="empty-section">No claims were extracted from this investigation.</p>
{/if}

{#if result.sources && result.sources.length > 0}
  <EvidenceBoard sources={result.sources} />
{:else}
  <p class="empty-section">No sources were found.</p>
{/if}

{#if result.narratives && result.narratives.length > 0}
  <NarrativeMap narratives={result.narratives} />
{:else}
  <p class="empty-section">No narrative analysis available.</p>
{/if}

{#if result.timeline && result.timeline.length > 0}
  <TimelineView timeline={result.timeline} />
{:else}
  <p class="empty-section">No timeline constructed.</p>
{/if}
```

4. Style the empty state:
```css
.empty-section {
  padding: 16px;
  text-align: center;
  font-size: 13px;
  color: var(--text-tertiary);
  font-style: italic;
}
```

## What NOT To Do

- Do NOT remove the abort button
- Do NOT change how results are stored in the inquiry store
- Do NOT modify the SSE event handling

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
