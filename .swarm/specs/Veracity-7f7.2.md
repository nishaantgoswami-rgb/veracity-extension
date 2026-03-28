# Investigation Shell UI: Main Component, Depth Selector, Progress View

## Bead: Veracity-7f7.2

## Goal
Replace `ResearchWorkspace.svelte` with `InvestigationWorkspace.svelte`. The new component has an investigation depth selector, query input, progressive loading as agents complete phases via SSE, and displays the executive summary when synthesis completes. This is the main container; individual evidence views are in Veracity-7f7.3.

## Files to Create
- `crates/desktop/ui/src/lib/components/InvestigationWorkspace.svelte` — main investigation UI
- `crates/desktop/ui/src/lib/components/InvestigationProgress.svelte` — phase progress indicators
- `crates/desktop/ui/src/lib/components/DepthSelector.svelte` — investigation depth picker

## Files to Modify
- `crates/desktop/ui/src/lib/components/SearchPage.svelte` (or equivalent parent) — swap ResearchWorkspace for InvestigationWorkspace

## Requirements

### 1. DepthSelector Component (`DepthSelector.svelte`)

A row of 3 selectable depth options: Quick Check, Investigation, Deep Investigation.

```svelte
<script lang="ts">
  import type { InvestigationDepth } from '../types/investigation';
  import { DEPTH_CONFIGS } from '../types/investigation';

  interface Props {
    depth: InvestigationDepth;
    onDepthChange: (depth: InvestigationDepth) => void;
    disabled?: boolean;
  }

  let { depth, onDepthChange, disabled = false }: Props = $props();

  const depths: InvestigationDepth[] = ['quick_check', 'investigation', 'deep'];
</script>

<div class="depth-selector">
  {#each depths as d}
    {@const config = DEPTH_CONFIGS[d]}
    <button
      class="depth-option"
      class:active={depth === d}
      onclick={() => onDepthChange(d)}
      {disabled}
      style={depth === d ? `--depth-accent: ${config.accent}` : ''}
    >
      <span class="depth-icon">{config.icon}</span>
      <span class="depth-label">{config.label}</span>
      <span class="depth-desc">{config.description}</span>
    </button>
  {/each}
</div>
```

Style the selector to match the existing design system (glass borders, subtle backgrounds, accent colors).

### 2. InvestigationProgress Component (`InvestigationProgress.svelte`)

Shows the current phase and progress through the investigation pipeline.

```svelte
<script lang="ts">
  import type { InvestigationPhase } from '../types/investigation';

  interface Props {
    currentPhase: InvestigationPhase;
    sourcesFound: number;
    claimsExtracted: number;
    currentTool: string;
  }

  let { currentPhase, sourcesFound, claimsExtracted, currentTool }: Props = $props();

  const phases: { id: InvestigationPhase; label: string }[] = [
    { id: 'decompose', label: 'Decomposing query' },
    { id: 'search', label: 'Searching sources' },
    { id: 'extract', label: 'Extracting content' },
    { id: 'analyze', label: 'Analyzing evidence' },
    { id: 'synthesize', label: 'Synthesizing findings' },
  ];

  function phaseStatus(phaseId: InvestigationPhase): 'done' | 'active' | 'pending' {
    const order = phases.map(p => p.id);
    const currentIdx = order.indexOf(currentPhase);
    const phaseIdx = order.indexOf(phaseId);
    if (phaseIdx < currentIdx) return 'done';
    if (phaseIdx === currentIdx) return 'active';
    return 'pending';
  }
</script>

<div class="inv-progress">
  <div class="inv-phases">
    {#each phases as phase}
      {@const status = phaseStatus(phase.id)}
      <div class="inv-phase" class:done={status === 'done'} class:active={status === 'active'}>
        <span class="inv-phase-dot"></span>
        <span class="inv-phase-label">{phase.label}</span>
      </div>
    {/each}
  </div>

  <div class="inv-stats">
    {#if sourcesFound > 0}
      <span class="inv-stat">{sourcesFound} sources found</span>
    {/if}
    {#if claimsExtracted > 0}
      <span class="inv-stat">{claimsExtracted} claims extracted</span>
    {/if}
    {#if currentTool}
      <span class="inv-tool">Running: {currentTool}</span>
    {/if}
  </div>
</div>
```

### 3. InvestigationWorkspace Component (`InvestigationWorkspace.svelte`)

The main component that ties everything together.

```svelte
<script lang="ts">
  import type { InvestigationDepth, InvestigationResult, InvestigationPhase } from '../types/investigation';
  import { investigate } from '../api/investigation';
  import DepthSelector from './DepthSelector.svelte';
  import InvestigationProgress from './InvestigationProgress.svelte';
  // Evidence view components will be added by Veracity-7f7.3
  // import ClaimsPanel from './ClaimsPanel.svelte';
  // import EvidenceBoard from './EvidenceBoard.svelte';
  // import NarrativeMap from './NarrativeMap.svelte';
  // import TimelineView from './TimelineView.svelte';

  // State
  let depth: InvestigationDepth = $state('investigation');
  let query = $state('');
  let isInvestigating = $state(false);
  let currentPhase: InvestigationPhase = $state('decompose');
  let sourcesFound = $state(0);
  let claimsExtracted = $state(0);
  let currentTool = $state('');
  let result: InvestigationResult | null = $state(null);
  let error: string | null = $state(null);
  let abortFn: (() => void) | null = $state(null);

  // Active view tab
  type ViewTab = 'summary' | 'claims' | 'sources' | 'narratives' | 'timeline';
  let activeTab: ViewTab = $state('summary');

  async function handleSubmit() {
    if (!query.trim() || isInvestigating) return;

    isInvestigating = true;
    error = null;
    result = null;
    sourcesFound = 0;
    claimsExtracted = 0;
    currentTool = '';
    currentPhase = 'decompose';

    try {
      const { abort, done } = await investigate(
        { query: query.trim(), depth },
        {
          onPhaseStart(phase) {
            currentPhase = phase as InvestigationPhase;
          },
          onToolCall(tool) {
            currentTool = tool;
          },
          onSourcesFound(count) {
            sourcesFound = count;
            if (currentPhase === 'decompose') currentPhase = 'search';
          },
          onClaimsExtracted(count) {
            claimsExtracted = count;
            if (currentPhase === 'search') currentPhase = 'extract';
          },
          onAnalysisUpdate() {
            currentPhase = 'analyze';
          },
          onComplete(r) {
            result = r;
            currentPhase = 'complete';
            isInvestigating = false;
          },
          onError(msg) {
            error = msg;
            isInvestigating = false;
          },
        }
      );

      abortFn = abort;
      await done;
    } catch (e) {
      error = e instanceof Error ? e.message : 'Unknown error';
      isInvestigating = false;
    }
  }

  function handleCancel() {
    abortFn?.();
    abortFn = null;
    isInvestigating = false;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSubmit();
    }
  }
</script>
```

The template should include:
1. **Empty state**: depth selector + query input + starters (similar to current ResearchWorkspace)
2. **In-progress state**: InvestigationProgress component showing phases + stats
3. **Complete state**: tab bar (Summary | Claims | Sources | Narratives | Timeline) + content

Follow the existing design patterns from `ResearchWorkspace.svelte`:
- Same CSS variables (--glass-border, --bg-primary, --text-primary, etc.)
- Same layout structure (topbar, main content, optional side panel)
- Same input component styling
- Same responsive breakpoints

### 4. Starter Questions

Replace the old mode-specific starters with investigation-focused starters:

```typescript
const starters = [
  'What are the key claims about this topic and where do they come from?',
  'How do different sources frame this story differently?',
  'Trace the timeline of events and identify any contradictions',
];
```

## Acceptance Criteria
- [ ] `InvestigationWorkspace.svelte` created with query input and depth selector
- [ ] `DepthSelector.svelte` shows Quick Check / Investigation / Deep with descriptions
- [ ] `InvestigationProgress.svelte` shows phase pipeline with active/done/pending states
- [ ] SSE events update progress in real-time (sources found, claims extracted, current phase)
- [ ] Cancel button stops the investigation via AbortController
- [ ] Complete state shows executive summary with tab bar for different views
- [ ] Follows existing design system (glass borders, CSS variables, responsive breakpoints)
- [ ] Parent component swapped from ResearchWorkspace to InvestigationWorkspace
- [ ] Starters updated for investigation context
- [ ] Error state displays with clear message

## Reference
See `crates/desktop/ui/src/lib/components/ResearchWorkspace.svelte` for the existing patterns to follow.
See `crates/desktop/ui/src/lib/api/investigation.ts` (Veracity-7f7.1) for the API client.
See `docs/0014-investigation-engine-cognee.md` section 5 for what the user sees.
