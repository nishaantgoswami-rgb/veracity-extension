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

    // Defer engine creation to next frame so layout is resolved
    const raf = requestAnimationFrame(() => {
      if (!canvasEl) return;
      engine = new OrganismEngine(canvasEl);
      engine.setQuery(query);
      engine.setPhase(inferPhaseFromLois(lois));
      engine.start();
    });

    // ResizeObserver for responsive canvas
    const ro = new ResizeObserver(() => {
      engine?.resize();
    });
    ro.observe(canvasEl.parentElement!);

    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
      engine?.destroy();
      engine = null;
      knownLoiIds.clear();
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

    // Add new LOIs via addTendrils (batch call with {id, label})
    const newLois = lois.filter(loi => !knownLoiIds.has(loi.id));
    if (newLois.length > 0) {
      engine.addTendrils(newLois.map(loi => ({ id: loi.id, label: loi.question })));
      for (const loi of newLois) {
        knownLoiIds.add(loi.id);
      }
    }

    // Update status transitions for all known LOIs
    for (const loi of lois) {
      if (loi.status === 'active') {
        engine.activateTendril(loi.id);
      } else if (loi.status === 'complete') {
        engine.completeTendril(loi.id, loi.evidenceCount, loi.claimCount);
      } else if (loi.status === 'dead_end') {
        engine.killTendril(loi.id);
      }
    }

    // Spawn evidence particles for active LOIs that have evidence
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
    min-height: 250px;
    flex: 1;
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
