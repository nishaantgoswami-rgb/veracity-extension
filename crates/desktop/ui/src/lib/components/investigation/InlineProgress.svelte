<script lang="ts">
  import type { ProgressMessage } from '../../types/inquiry';
  import InvestigationOrganism from './InvestigationOrganism.svelte';
  import EvidenceStream from './EvidenceStream.svelte';

  let { message, onAbort, query = '' }: { message: ProgressMessage; onAbort?: () => void; query?: string } = $props();

  const KIND_META: Record<string, { color: string; label: string }> = {
    search:   { color: 'var(--source-government)', label: 'Search' },
    read:     { color: 'var(--source-independent)', label: 'Read' },
    extract:  { color: 'var(--accent-warning)', label: 'Extract' },
    graph:    { color: 'var(--accent-success)', label: 'Graph' },
    crossref: { color: 'var(--source-government)', label: 'Cross-ref' },
    source:   { color: 'var(--provenance-high)', label: 'Source' },
    claim:    { color: 'var(--accent-warning)', label: 'Claim' },
    phase:    { color: 'var(--source-government)', label: 'Phase' },
    delegate: { color: 'var(--source-independent)', label: 'Delegate' },
    thinking: { color: 'var(--source-government)', label: 'Thinking' },
    classify: { color: 'var(--source-independent)', label: 'Classify' },
    plan:     { color: 'var(--source-government)', label: 'Plan' },
    evaluate: { color: 'var(--source-substack)', label: 'Evaluate' },
    critique: { color: 'var(--accent-danger)', label: 'Critique' },
    evidence: { color: 'var(--accent-success)', label: 'Evidence' },
  };

  // v2 LOI tracking
  interface LiveLOI {
    id: string;
    question: string;
    status: 'planned' | 'active' | 'complete' | 'dead_end';
    priority: number;
    evidenceCount: number;
    claimCount: number;
  }

  // Compute LOI state, working model, and critique from activities (pure derivation, no $effect)
  let lois = $derived.by(() => {
    const result: LiveLOI[] = [];
    for (const a of message.activities) {
      if (a.kind === 'plan' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          if (d.id && !result.find(l => l.id === d.id)) {
            result.push({ id: d.id, question: d.question || a.message, status: 'planned', priority: d.priority || 5, evidenceCount: 0, claimCount: 0 });
          }
        } catch { /* ignore */ }
      } else if (a.kind === 'search' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          const loi = result.find(l => l.id === d.id);
          if (loi) loi.status = 'active';
        } catch { /* ignore */ }
      } else if (a.kind === 'evidence' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          const loi = result.find(l => l.id === d.id);
          if (loi) {
            loi.status = 'complete';
            loi.evidenceCount = d.evidence_count || 0;
            loi.claimCount = d.claim_count || 0;
          }
        } catch { /* ignore */ }
      }
    }
    return result;
  });

  let workingModel = $derived.by(() => {
    let model = { confidence: 0, stability: 'shifting', iteration: 0, keyClaimsCount: 0 };
    for (const a of message.activities) {
      if (a.kind === 'evaluate' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          if (d.confidence !== undefined) {
            model = { confidence: d.confidence, stability: d.stability || 'shifting', iteration: d.iteration || 0, keyClaimsCount: d.key_claims_count || 0 };
          }
        } catch { /* ignore */ }
      }
    }
    return model;
  });

  let critiqueResult = $derived.by(() => {
    for (const a of [...message.activities].reverse()) {
      if (a.kind === 'critique' && a.detail) {
        try { return JSON.parse(a.detail); } catch { /* ignore */ }
      }
    }
    return null;
  });

  let reversedActivities = $derived([...message.activities].reverse());
  let isComplete = $derived(message.phase === 'complete');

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

  let isSynthesizing = $derived(message.phase === 'synthesizing');

  // Phase progression bar
  const PHASES = ['Understanding', 'Planning', 'Gathering', 'Analysis', 'Synthesis', 'Critique'] as const;
  const PHASE_KEY_MAP: Record<string, string> = {
    understanding: 'Understanding',
    planning:      'Planning',
    gathering:     'Gathering',
    analysis:      'Analysis',
    synthesizing:  'Synthesis',
    critique:      'Critique',
    complete:      'Critique', // past the last phase
  };

  let currentPhaseLabel = $derived(PHASE_KEY_MAP[message.phase] ?? '');

  function isCurrentPhase(phase: string): boolean {
    return currentPhaseLabel === phase && !isComplete;
  }

  function isPastPhase(phase: string): boolean {
    const currentIdx = PHASES.indexOf(currentPhaseLabel as typeof PHASES[number]);
    const phaseIdx   = PHASES.indexOf(phase as typeof PHASES[number]);
    return isComplete ? true : (currentIdx > phaseIdx && phaseIdx >= 0);
  }

  // Build the activity segments for the visual bar
  // Each activity becomes a colored segment showing the investigation pattern
  let activitySegments = $derived(
    message.activities
      .filter(a => a.kind !== 'phase' && a.kind !== 'source' && a.kind !== 'claim')
      .map(a => ({
        id: a.id,
        color: KIND_META[a.kind]?.color ?? 'var(--source-government)',
        kind: a.kind,
      }))
  );

  // Count activities by kind (for the legend)
  let kindCounts = $derived(() => {
    const counts = new Map<string, number>();
    for (const a of message.activities) {
      if (a.kind === 'phase') continue;
      counts.set(a.kind, (counts.get(a.kind) ?? 0) + 1);
    }
    return counts;
  });

  let activeKinds = $derived(
    [...kindCounts().entries()]
      .filter(([_, count]) => count > 0)
      .sort((a, b) => b[1] - a[1])
  );
</script>

<div class="ilp-card" class:ilp-card--complete={isComplete}>
  {#if !isComplete}
    <div class="ilp-pulse-bar" class:ilp-synth={isSynthesizing}></div>
  {:else}
    <div class="ilp-done-bar"></div>
  {/if}

  <div class="ilp-inner">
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

    {#if !isComplete}
      <!-- Activity bar -->
      {#if activitySegments.length > 0}
        <div class="ilp-viz">
          <div class="ilp-bar">
            {#each activitySegments as seg (seg.id)}
              <div class="ilp-seg" style="background: {seg.color}"></div>
            {/each}
            <div class="ilp-seg-cursor"></div>
          </div>
          <div class="ilp-legend">
            {#each activeKinds as [kind, count]}
              <div class="ilp-legend-item">
                <div class="ilp-legend-dot" style="background: {KIND_META[kind]?.color ?? 'var(--source-government)'}"></div>
                <span class="ilp-legend-count">{count}</span>
                <span class="ilp-legend-label">{KIND_META[kind]?.label ?? kind}</span>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      <!-- Phase progression bar -->
      <div class="phase-bar">
        {#each PHASES as phase, i}
          <div class="phase-step" class:active={isCurrentPhase(phase)} class:done={isPastPhase(phase)}>
            <span class="phase-dot"></span>
            <span class="phase-label">{phase}</span>
          </div>
          {#if i < PHASES.length - 1}<div class="phase-connector"></div>{/if}
        {/each}
      </div>

      <!-- Live activity feed -->
      {#if message.activities.length === 0}
        <div class="skeleton" style="width: 80%; height: 12px; margin-bottom: 8px;"></div>
        <div class="skeleton" style="width: 60%; height: 12px; margin-bottom: 8px;"></div>
        <div class="skeleton" style="width: 40%; height: 12px;"></div>
      {:else if reversedActivities.length > 0}
        <div class="ilp-feed">
          {#each reversedActivities.slice(0, 10) as entry (entry.id)}
            <div class="ilp-entry">
              <div class="ilp-entry-dot" style="--kind-color: {KIND_META[entry.kind]?.color ?? 'var(--source-government)'}; background: var(--kind-color)"></div>
              <span class="ilp-entry-msg">{entry.message}</span>
            </div>
          {/each}
          {#if reversedActivities.length > 10}
            <div class="ilp-entry-more">+{reversedActivities.length - 10} earlier</div>
          {/if}
        </div>
      {/if}

      <!-- Organism: transitions in when LOIs exist (analysis/synthesis phase) -->
      {#if lois.length > 0}
        <div class="ilp-organism">
          <InvestigationOrganism
            {query}
            {lois}
            phase={message.phase}
            confidence={workingModel.confidence}
            stability={workingModel.stability}
          />
        </div>
      {/if}
    {/if}

    <!-- Evidence Stream + Stats -->
    <EvidenceStream
      sourcesFound={message.sourcesFound}
      claimsExtracted={message.claimsExtracted}
      confidence={workingModel.confidence}
      stability={workingModel.stability}
      {recentEvidence}
    />

    <!-- Critique result -->
    {#if critiqueResult}
      <div class="ilp-critique" class:ilp-critique-pass={critiqueResult.passed} class:ilp-critique-fail={!critiqueResult.passed}>
        {critiqueResult.passed ? 'Quality check passed' : 'Quality issues found'}
        ({Math.round(critiqueResult.quality * 100)}%)
      </div>
    {/if}
  </div>
</div>

<style>
  .ilp-card {
    display: flex;
    flex-direction: row;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 0.625rem;
    overflow: hidden;
    margin: 0.25rem 0;
  }

  /* ── Left border indicator ── */
  .ilp-pulse-bar {
    width: 3px;
    flex-shrink: 0;
    background: var(--accent-primary);
    animation: ilp-bar-pulse 2s ease-in-out infinite;
  }

  .ilp-pulse-bar.ilp-synth {
    background: var(--accent-warning);
    animation: ilp-bar-pulse-synth 1.2s ease-in-out infinite;
  }

  @keyframes ilp-bar-pulse {
    0%, 100% { opacity: 1; }
    50%      { opacity: 0.3; }
  }

  @keyframes ilp-bar-pulse-synth {
    0%, 100% { opacity: 1; }
    50%      { opacity: 0.25; }
  }

  .ilp-done-bar {
    width: 3px;
    flex-shrink: 0;
    background: var(--accent-success);
  }

  .ilp-inner {
    flex: 1;
    min-width: 0;
    padding: 0.625rem 0.75rem 0.625rem 0.625rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  /* ── Header ── */
  .ilp-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }

  .ilp-status {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }

  .ilp-pulse-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent-primary);
    flex-shrink: 0;
    animation: ilp-dot-glow 2s ease-in-out infinite;
  }

  .ilp-synth-dot {
    background: var(--accent-warning);
  }

  @keyframes ilp-dot-glow {
    0%, 100% { opacity: 0.4; box-shadow: 0 0 3px currentColor; }
    50%      { opacity: 1;   box-shadow: 0 0 10px currentColor; }
  }

  .ilp-status-label {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-secondary);
    flex-shrink: 0;
  }

  .ilp-stats-inline {
    font-size: 0.72rem;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .ilp-abort {
    flex-shrink: 0;
    font-size: 0.65rem;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-danger) 40%, transparent);
    border-radius: 0.3rem;
    padding: 0.2rem 0.5rem;
    cursor: pointer;
    transition: background 0.15s, border-color 0.15s;
    line-height: 1;
  }

  .ilp-abort:hover {
    background: color-mix(in srgb, var(--accent-danger) 22%, transparent);
    border-color: var(--accent-danger);
  }

  /* ── Organism (appears during analysis/synthesis) ── */
  .ilp-organism {
    height: 220px;
    border-radius: 8px;
    overflow: hidden;
    background: var(--glass-bg-dark);
    animation: ilp-organism-in 0.5s ease-out;
  }

  @keyframes ilp-organism-in {
    from { opacity: 0; transform: scale(0.95); }
    to   { opacity: 1; transform: scale(1); }
  }

  /* ── Activity visualization ── */
  .ilp-viz {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ilp-bar {
    display: flex;
    align-items: stretch;
    gap: 2px;
    height: 6px;
    border-radius: 3px;
    overflow: hidden;
    background: var(--bg-tertiary);
  }

  .ilp-seg {
    flex: 0 0 auto;
    width: 8px;
    min-width: 4px;
    border-radius: 1px;
    animation: ilp-seg-in 0.25s ease-out;
    transition: opacity 0.2s;
  }

  .ilp-seg:last-of-type:not(.ilp-seg-cursor) {
    animation: ilp-seg-in 0.25s ease-out, ilp-seg-glow 1.5s ease-in-out infinite;
  }

  @keyframes ilp-seg-in {
    from { transform: scaleX(0); opacity: 0; }
    to   { transform: scaleX(1); opacity: 1; }
  }

  @keyframes ilp-seg-glow {
    0%, 100% { opacity: 0.8; }
    50%      { opacity: 1; }
  }

  .ilp-seg-cursor {
    flex: 0 0 auto;
    width: 4px;
    background: var(--accent-primary);
    border-radius: 1px;
    animation: ilp-cursor-blink 0.8s ease-in-out infinite;
  }

  @keyframes ilp-cursor-blink {
    0%, 100% { opacity: 0.2; }
    50%      { opacity: 0.9; }
  }

  /* ── Legend ── */
  .ilp-legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
  }

  .ilp-legend-item {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .ilp-legend-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .ilp-legend-label {
    font-size: 0.6rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .ilp-legend-count {
    font-size: 0.6rem;
    font-weight: 700;
    color: var(--text-secondary);
    font-variant-numeric: tabular-nums;
  }

  /* ── Activity feed ── */
  .ilp-feed {
    max-height: 280px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    scrollbar-width: thin;
    scrollbar-color: var(--glass-border) transparent;
  }

  .ilp-feed::-webkit-scrollbar {
    width: 3px;
  }

  .ilp-feed::-webkit-scrollbar-thumb {
    background: var(--glass-border);
    border-radius: 2px;
  }

  .ilp-entry {
    display: flex;
    align-items: flex-start;
    gap: 0.4rem;
    animation: ilp-slide-in 0.18s ease-out both;
  }

  @keyframes ilp-slide-in {
    from { opacity: 0; transform: translateY(-6px); }
    to   { opacity: 1; transform: translateY(0); }
  }

  .ilp-entry-dot {
    flex-shrink: 0;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--kind-color);
    margin-top: 0.3rem;
    opacity: 0.85;
  }

  .ilp-entry-msg {
    font-size: 0.73rem;
    color: var(--text-secondary);
    line-height: 1.45;
    word-break: break-word;
  }

  .ilp-entry-more {
    font-size: 0.65rem;
    color: var(--text-muted);
    padding-left: 1rem;
    font-style: italic;
  }

  /* ── LOI cards (v2) ── */
  .ilp-loi-section { margin-top: 2px; }
  .ilp-loi-header { font-size: 0.6rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.05em; margin-bottom: 4px; }
  .ilp-loi-cards { display: flex; flex-direction: column; gap: 3px; }
  .ilp-loi-card { display: flex; align-items: center; gap: 6px; font-size: 0.73rem; padding: 3px 6px; border-radius: 4px; background: var(--glass-border-light); }
  .ilp-loi-active { background: color-mix(in srgb, var(--accent-warning) 8%, transparent); }
  .ilp-loi-complete { opacity: 0.7; }
  .ilp-loi-dead { opacity: 0.4; text-decoration: line-through; }
  .ilp-loi-dot { width: 6px; height: 6px; border-radius: 50%; flex-shrink: 0; }
  .ilp-loi-question { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; color: var(--text-secondary); }
  .ilp-loi-stats { font-size: 0.6rem; color: var(--text-muted); flex-shrink: 0; }

  /* ── Working model (v2) ── */
  .ilp-wm { display: flex; align-items: center; gap: 8px; font-size: 0.65rem; }
  .ilp-wm-bar { flex: 1; height: 4px; background: var(--bg-tertiary); border-radius: 2px; overflow: hidden; }
  .ilp-wm-fill { height: 100%; background: var(--source-government); transition: width 0.5s ease; border-radius: 2px; }
  .ilp-wm-badge { color: var(--text-muted); }
  .ilp-wm-iter { color: var(--text-muted); opacity: 0.7; }

  /* ── Critique (v2) ── */
  .ilp-critique { font-size: 0.65rem; padding: 4px 8px; border-radius: 4px; }
  .ilp-critique-pass { background: color-mix(in srgb, var(--accent-success) 10%, transparent); color: var(--accent-success); }
  .ilp-critique-fail { background: color-mix(in srgb, var(--accent-danger) 10%, transparent); color: var(--accent-danger); }

  /* ── Complete state ── */
  .ilp-card--complete {
    border-color: color-mix(in srgb, var(--accent-success) 20%, transparent);
  }

  /* ── Skeleton loading ── */
  .skeleton {
    background: linear-gradient(90deg, var(--bg-secondary) 25%, var(--bg-tertiary) 50%, var(--bg-secondary) 75%);
    background-size: 200% 100%;
    animation: skeleton-shimmer 1.5s ease-in-out infinite;
    border-radius: 4px;
  }

  @keyframes skeleton-shimmer {
    0% { background-position: -200% 0; }
    100% { background-position: 200% 0; }
  }

  /* ── Phase progression bar ── */
  .phase-bar {
    display: flex;
    align-items: center;
    gap: 0;
    margin-bottom: 4px;
    overflow-x: auto;
    scrollbar-width: none;
  }

  .phase-bar::-webkit-scrollbar {
    display: none;
  }

  .phase-step {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .phase-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--border-primary);
    flex-shrink: 0;
    transition: background 0.3s, box-shadow 0.3s;
  }

  .phase-step.active .phase-dot {
    background: var(--accent-primary);
    box-shadow: 0 0 6px var(--accent-primary);
  }

  .phase-step.done .phase-dot {
    background: var(--accent-success);
  }

  .phase-label {
    font-size: 10px;
    font-family: var(--font-mono, monospace);
    color: var(--text-tertiary);
    white-space: nowrap;
    transition: color 0.3s;
  }

  .phase-step.active .phase-label {
    color: var(--accent-primary);
  }

  .phase-step.done .phase-label {
    color: var(--accent-success);
  }

  .phase-connector {
    width: 16px;
    height: 1px;
    background: var(--border-primary);
    flex-shrink: 0;
    margin: 0 2px;
  }
</style>
