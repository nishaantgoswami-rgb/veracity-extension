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
  let engine: OrganismEngine | null = $state(null);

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
  // NOTE: Always read reactive deps (query, lois, confidence, stability, engine) BEFORE
  // any early return, so Svelte 5 tracks them for re-runs.

  // Query changes
  $effect(() => {
    const q = query;
    const e = engine;
    e?.setQuery(q);
  });

  // Confidence changes
  $effect(() => {
    const c = confidence;
    const s = stability;
    void s;
    const e = engine;
    e?.setConfidence(c);
  });

  // Phase changes (combine backend phase + LOI inference)
  $effect(() => {
    const currentLois = lois;
    const e = engine;
    if (!e) return;
    e.setPhase(inferPhaseFromLois(currentLois));
  });

  // LOI changes — diff against known set, call engine methods
  $effect(() => {
    const currentLois = lois;
    const e = engine;
    if (!e || currentLois.length === 0) return;

    // Add new tendrils (preserves existing ones)
    const newLois = currentLois.filter(loi => !knownLoiIds.has(loi.id));
    if (newLois.length > 0) {
      e.addTendrils(currentLois.map(loi => ({ id: loi.id, label: loi.question })));
      for (const loi of newLois) {
        knownLoiIds.add(loi.id);
      }
    }

    // Update status transitions for all known LOIs
    for (const loi of currentLois) {
      if (loi.status === 'active') {
        e.activateTendril(loi.id);
      } else if (loi.status === 'complete') {
        e.completeTendril(loi.id, loi.evidenceCount, loi.claimCount);
      } else if (loi.status === 'dead_end') {
        e.killTendril(loi.id);
      }
    }

    // Spawn evidence particles for active LOIs that have evidence
    for (const loi of currentLois) {
      if (loi.status === 'active' && loi.evidenceCount > 0) {
        e.addEvidence(loi.id);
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
    height: 100%;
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
