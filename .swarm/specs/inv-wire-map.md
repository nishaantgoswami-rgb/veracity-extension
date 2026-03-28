# Wire InvestigationMap + EvidenceStream into InlineProgress

## What to Build

Modify `crates/desktop/ui/src/lib/components/investigation/InlineProgress.svelte` to show the Map + Stream when v2 LOI data is available.

## Changes

### 1. Add imports at top of script

```typescript
import InvestigationMap from './InvestigationMap.svelte';
import EvidenceStream from './EvidenceStream.svelte';
```

### 2. Add recentEvidence derived state

After the existing `critiqueResult` state, add:

```typescript
// Build recent evidence from activities
let recentEvidence = $derived(
  message.activities
    .filter(a => a.kind === 'evidence' && a.detail)
    .map(a => {
      try {
        const d = JSON.parse(a.detail!);
        return { id: d.id || String(a.id), title: d.title || a.message, source_url: d.source_url || '', ts: a.ts };
      } catch { return null; }
    })
    .filter((e): e is NonNullable<typeof e> => e !== null)
);

let hasV2Data = $derived(lois.length > 0);
```

### 3. Replace the template body

Find the `<div class="ilp-inner">` block. Replace the content between `<!-- Row 1: Status + abort -->` and the closing `</div>` of `.ilp-inner` with:

```svelte
    <!-- Row 1: Status + abort -->
    <div class="ilp-header">
      <div class="ilp-status">
        {#if !isComplete}
          <div class="ilp-pulse-dot" class:ilp-synth-dot={isSynthesizing}></div>
          <span class="ilp-status-label">
            {isSynthesizing ? 'Synthesizing' : 'Investigating'}
          </span>
        {/if}
        <span class="ilp-stats-inline">
          {message.sourcesFound} sources · {message.claimsExtracted} claims · {message.activities.length} actions
        </span>
      </div>

      {#if onAbort && !isComplete}
        <button class="ilp-abort" onclick={onAbort} aria-label="Abort investigation">
          Abort
        </button>
      {/if}
    </div>

    {#if hasV2Data && !isComplete}
      <!-- v2 layout: Map + Stream -->
      <InvestigationMap
        query={message.activities.find(a => a.kind === 'phase')?.message?.replace('Starting investigation...', '') || ''}
        {lois}
        phase={message.phase}
        confidence={workingModel.confidence}
        stability={workingModel.stability}
      />
      <EvidenceStream
        sourcesFound={message.sourcesFound}
        claimsExtracted={message.claimsExtracted}
        confidence={workingModel.confidence}
        stability={workingModel.stability}
        {recentEvidence}
      />
    {:else if !isComplete}
      <!-- v1 fallback: activity bar + feed -->
      {#if activitySegments.length > 0}
        <div class="ilp-viz">
          <div class="ilp-bar">
            {#each activitySegments as seg (seg.id)}
              <div class="ilp-seg" style="background: {seg.color}" title="{seg.kind}"></div>
            {/each}
            {#if !isSynthesizing}
              <div class="ilp-seg-cursor"></div>
            {/if}
          </div>
          <div class="ilp-legend">
            {#each activeKinds as [kind, count]}
              <div class="ilp-legend-item">
                <span class="ilp-legend-dot" style="background: {KIND_META[kind]?.color ?? '#7ab8e6'}"></span>
                <span class="ilp-legend-label">{KIND_META[kind]?.label ?? kind}</span>
                <span class="ilp-legend-count">{count}</span>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      {#if reversedActivities.length > 0}
        <div class="ilp-feed">
          {#each reversedActivities.slice(0, 6) as entry (entry.id)}
            <div class="ilp-entry" style="--kind-color: {KIND_META[entry.kind]?.color ?? '#7ab8e6'}">
              <span class="ilp-entry-dot"></span>
              <span class="ilp-entry-msg">{entry.message}</span>
            </div>
          {/each}
          {#if reversedActivities.length > 6}
            <div class="ilp-entry-more">...and {reversedActivities.length - 6} earlier actions</div>
          {/if}
        </div>
      {/if}
    {/if}

    <!-- Critique result (shown in both v1 and v2) -->
    {#if critiqueResult}
      <div class="ilp-critique" class:ilp-critique-pass={critiqueResult.passed} class:ilp-critique-fail={!critiqueResult.passed}>
        {critiqueResult.passed ? 'Quality check passed' : 'Quality issues found'}
        ({Math.round(critiqueResult.quality * 100)}%)
      </div>
    {/if}
```

### 4. Remove the old LOI cards and working model sections

Delete the `<!-- Row 3: LOI cards (v2) -->`, `<!-- Row 4: Working model + critique (v2) -->`, and `<!-- Row 5: Activity feed -->` blocks — they are replaced by the Map + Stream above.

## Key behavior

- When `lois.length > 0` (v2 events flowing): show InvestigationMap + EvidenceStream
- When no LOIs (v1 fallback): show the existing activity bar + text feed
- Critique result always shown at bottom when available
- The query prop for InvestigationMap comes from the first activity message or the thread context
