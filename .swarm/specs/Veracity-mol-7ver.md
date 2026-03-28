# InvestigationOrganism.svelte — Svelte 5 Wrapper

## What to Build

Create `crates/desktop/ui/src/lib/components/investigation/InvestigationOrganism.svelte`

A Svelte 5 component that wraps the `OrganismEngine` Canvas class, mapping reactive props to engine method calls. This is a drop-in replacement for `InvestigationMap.svelte` with the same prop interface.

## Context

`InlineProgress.svelte` currently renders `<InvestigationMap>` with these props:

```svelte
<InvestigationMap
  {query}
  {lois}
  phase={message.phase}
  confidence={workingModel.confidence}
  stability={workingModel.stability}
/>
```

This component must accept the same props so the wiring change (see `organism-wire.md`) is a single import swap + tag rename.

## Props Interface (matches InvestigationMap.svelte)

```typescript
interface MapLOI {
  id: string;
  question: string;
  status: 'planned' | 'active' | 'complete' | 'dead_end';
  evidenceCount: number;
  claimCount: number;
}

// Props:
query: string;
lois: MapLOI[];
phase: string;             // 'investigating' | 'synthesizing' | 'complete'
confidence: number;        // 0..1
stability: string;         // 'shifting' | 'stabilizing' | 'stable'
```

## File

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { OrganismEngine } from './OrganismEngine';
  import type { OrganismPhase } from './OrganismEngine';

  // ── Props (same interface as InvestigationMap) ──

  interface MapLOI {
    id: string;
    question: string;
    status: 'planned' | 'active' | 'complete' | 'dead_end';
    evidenceCount: number;
    claimCount: number;
  }

  let {
    query = '',
    lois = [] as MapLOI[],
    phase = '',
    confidence = 0,
    stability = 'shifting',
  }: {
    query: string;
    lois: MapLOI[];
    phase: string;
    confidence: number;
    stability: string;
  } = $props();

  // ── Engine instance ──

  let canvasEl: HTMLCanvasElement | undefined = $state();
  let engine: OrganismEngine | null = null;

  // Track which LOI ids have been added to engine
  let knownLoiIds = new Set<string>();

  // ── Map InvestigationPhase string to OrganismPhase ──

  function mapPhase(p: string): OrganismPhase {
    // The backend sends 'investigating' and 'synthesizing'.
    // Map these to organism lifecycle phases based on LOI activity.
    if (p === 'complete') return 'complete';
    if (p === 'synthesizing') return 'synthesizing';
    // During 'investigating', infer sub-phase from LOI states
    return 'understanding'; // default, will be refined by LOI effects
  }

  function inferPhaseFromLois(loiList: MapLOI[]): OrganismPhase {
    if (phase === 'complete') return 'complete';
    if (phase === 'synthesizing') return 'synthesizing';
    if (loiList.length === 0) return 'understanding';

    const hasActive = loiList.some(l => l.status === 'active');
    const allSettled = loiList.every(l => l.status === 'complete' || l.status === 'dead_end');
    const hasPlanned = loiList.some(l => l.status === 'planned');

    if (allSettled && loiList.length > 0) return 'analyzing';
    if (hasActive) return 'gathering';
    if (hasPlanned) return 'planning';
    return 'understanding';
  }

  // ── Lifecycle ──

  onMount(() => {
    if (!canvasEl) return;
    engine = new OrganismEngine(canvasEl);
    engine.setQuery(query);
    engine.setPhase(mapPhase(phase));
    engine.start();

    // ResizeObserver for responsive canvas
    const ro = new ResizeObserver(() => {
      engine?.resize();
    });
    ro.observe(canvasEl.parentElement!);

    return () => {
      ro.disconnect();
      engine?.destroy();
      engine = null;
    };
  });

  // ── Reactive Effects ──

  // Query changes
  $effect(() => {
    engine?.setQuery(query);
  });

  // Confidence changes
  $effect(() => {
    engine?.setConfidence(confidence);
  });

  // Phase changes (combine backend phase + LOI inference)
  $effect(() => {
    const inferredPhase = inferPhaseFromLois(lois);
    engine?.setPhase(inferredPhase);
  });

  // LOI changes — diff against known set, call engine methods
  $effect(() => {
    if (!engine) return;

    const currentIds = new Set(lois.map(l => l.id));

    // Add new LOIs
    for (const loi of lois) {
      if (!knownLoiIds.has(loi.id)) {
        engine.addTendril(loi.id, loi.question, 5);
        knownLoiIds.add(loi.id);
      }

      // Update status transitions
      if (loi.status === 'active') {
        engine.activateTendril(loi.id);
      } else if (loi.status === 'complete') {
        engine.completeTendril(loi.id, loi.evidenceCount, loi.claimCount);
      } else if (loi.status === 'dead_end') {
        engine.killTendril(loi.id);
      }
    }

    // Spawn evidence particles for active LOIs with evidence
    for (const loi of lois) {
      if (loi.status === 'active' && loi.evidenceCount > 0) {
        engine.addEvidence(loi.id);
      }
    }
  });
</script>

<div class="organism-wrap">
  <canvas bind:this={canvasEl} class="organism-canvas"></canvas>
</div>

<style>
  .organism-wrap {
    width: 100%;
    height: 280px;
    position: relative;
    overflow: hidden;
    border-radius: 8px;
  }

  .organism-canvas {
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
```

## Prop-to-Engine Mapping Summary

| Prop         | Engine Method                               | When                      |
|--------------|---------------------------------------------|---------------------------|
| `query`      | `setQuery(query)`                           | On change                 |
| `confidence` | `setConfidence(confidence)`                 | On change                 |
| `phase`      | `setPhase(inferredPhase)`                   | On phase or lois change   |
| `lois` (new) | `addTendril(id, question, priority)`        | When new LOI id appears   |
| `lois` (status=active)   | `activateTendril(id)`            | On status change          |
| `lois` (status=complete) | `completeTendril(id, ev, cl)`    | On status change          |
| `lois` (status=dead_end) | `killTendril(id)`                | On status change          |
| `lois` (active+evidence) | `addEvidence(id)`                | When evidence arrives     |
| `stability`  | (not directly mapped — used via phase inference) | N/A                  |

## Verification

1. Component renders a `<canvas>` element inside a wrapper div
2. Canvas fills the wrapper (280px height, 100% width)
3. ResizeObserver keeps canvas dimensions synced
4. Engine starts on mount, stops on destroy (no animation leak)
5. All LOI status transitions drive the correct engine method
6. Phase inference produces the right organism phase from backend phase + LOI states

## Notes for Implementer

- `bind:this={canvasEl}` is Svelte 5 syntax for getting the DOM element
- `onMount` returns a cleanup function — this is where `destroy()` is called
- The `knownLoiIds` set prevents duplicate `addTendril` calls when `lois` array updates reactively
- `inferPhaseFromLois` provides finer-grained phase mapping than the backend's 3-phase model (`investigating`/`synthesizing`/`complete`) — it splits `investigating` into `understanding`, `planning`, `gathering`, and `analyzing` based on LOI states
- The `stability` prop is not directly mapped to an engine method because phase inference handles the behavioral change. If future specs need it, add a `setStability()` method to the engine.
- The height of 280px matches the approximate rendered height of the old SVG map (which had `max-height: 300px`).
