<script lang="ts">
  import type { ProgressMessage, ActivityKind } from '../../types/thread';

  let { message, onAbort }: { message: ProgressMessage; onAbort?: () => void } = $props();

  const KIND_META: Record<string, { color: string; label: string }> = {
    search:   { color: '#7ab8e6', label: 'Search' },
    read:     { color: '#a78bfa', label: 'Read' },
    extract:  { color: '#f59e0b', label: 'Extract' },
    graph:    { color: '#34d399', label: 'Graph' },
    crossref: { color: '#60a5fa', label: 'Cross-ref' },
    source:   { color: '#3fb950', label: 'Source' },
    claim:    { color: '#f59e0b', label: 'Claim' },
    phase:    { color: '#7ab8e6', label: 'Phase' },
    delegate: { color: '#c084fc', label: 'Delegate' },
    thinking: { color: '#7ab8e6', label: 'Thinking' },
    classify: { color: '#818cf8', label: 'Classify' },
    plan:     { color: '#38bdf8', label: 'Plan' },
    evaluate: { color: '#fb923c', label: 'Evaluate' },
    critique: { color: '#f472b6', label: 'Critique' },
    evidence: { color: '#34d399', label: 'Evidence' },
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

  let lois = $state<LiveLOI[]>([]);
  let workingModel = $state({ confidence: 0, stability: 'shifting', iteration: 0, keyClaimsCount: 0 });
  let critiqueResult = $state<{ passed: boolean; quality: number; issues: string[] } | null>(null);

  // Update LOI state from activities
  $effect(() => {
    for (const a of message.activities) {
      if (a.kind === 'plan' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          if (d.id && !lois.find(l => l.id === d.id)) {
            lois = [...lois, { id: d.id, question: d.question || a.message, status: 'planned', priority: d.priority || 5, evidenceCount: 0, claimCount: 0 }];
          }
        } catch { /* ignore */ }
      } else if (a.kind === 'search' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          if (d.id) lois = lois.map(l => l.id === d.id ? { ...l, status: 'active' as const } : l);
        } catch { /* ignore */ }
      } else if (a.kind === 'evidence' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          if (d.id) {
            lois = lois.map(l => l.id === d.id ? { ...l, status: 'complete' as const, evidenceCount: d.evidence_count || 0, claimCount: d.claim_count || 0 } : l);
          }
        } catch { /* ignore */ }
      } else if (a.kind === 'evaluate' && a.detail) {
        try {
          const d = JSON.parse(a.detail);
          if (d.confidence !== undefined) {
            workingModel = { confidence: d.confidence, stability: d.stability || 'shifting', iteration: d.iteration || 0, keyClaimsCount: d.key_claims_count || 0 };
          }
        } catch { /* ignore */ }
      } else if (a.kind === 'critique' && a.detail) {
        try {
          critiqueResult = JSON.parse(a.detail);
        } catch { /* ignore */ }
      }
    }
  });

  let reversedActivities = $derived([...message.activities].reverse());
  let isComplete = $derived(message.phase === 'complete');
  let isSynthesizing = $derived(message.phase === 'synthesizing');

  // Build the activity segments for the visual bar
  // Each activity becomes a colored segment showing the investigation pattern
  let activitySegments = $derived(
    message.activities
      .filter(a => a.kind !== 'phase' && a.kind !== 'source' && a.kind !== 'claim')
      .map(a => ({
        id: a.id,
        color: KIND_META[a.kind]?.color ?? '#7ab8e6',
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

    <!-- Row 2: Activity visualization bar -->
    {#if !isComplete && activitySegments.length > 0}
      <div class="ilp-viz">
        <!-- The pulse bar — each segment is an action, colored by type -->
        <div class="ilp-bar">
          {#each activitySegments as seg (seg.id)}
            <div
              class="ilp-seg"
              style="background: {seg.color}"
              title="{seg.kind}"
            ></div>
          {/each}
          <!-- Trailing pulse to show it's still active -->
          {#if !isSynthesizing}
            <div class="ilp-seg-cursor"></div>
          {/if}
        </div>

        <!-- Activity type legend -->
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

    <!-- Row 3: LOI cards (v2) -->
    {#if lois.length > 0}
      <div class="ilp-loi-section">
        <div class="ilp-loi-header">Lines of Inquiry</div>
        <div class="ilp-loi-cards">
          {#each lois as loi (loi.id)}
            <div class="ilp-loi-card" class:ilp-loi-active={loi.status === 'active'} class:ilp-loi-complete={loi.status === 'complete'} class:ilp-loi-dead={loi.status === 'dead_end'}>
              <span class="ilp-loi-dot" style="background: {loi.status === 'planned' ? '#60a5fa' : loi.status === 'active' ? '#fbbf24' : loi.status === 'complete' ? '#34d399' : '#f87171'}"></span>
              <span class="ilp-loi-question">{loi.question}</span>
              {#if loi.status === 'complete'}
                <span class="ilp-loi-stats">{loi.evidenceCount}e {loi.claimCount}c</span>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    {/if}

    <!-- Row 4: Working model + critique (v2) -->
    {#if workingModel.confidence > 0}
      <div class="ilp-wm">
        <div class="ilp-wm-bar">
          <div class="ilp-wm-fill" style="width: {workingModel.confidence * 100}%"></div>
        </div>
        <span class="ilp-wm-badge">{workingModel.stability}</span>
        <span class="ilp-wm-iter">cycle {workingModel.iteration}</span>
      </div>
    {/if}

    {#if critiqueResult}
      <div class="ilp-critique" class:ilp-critique-pass={critiqueResult.passed} class:ilp-critique-fail={!critiqueResult.passed}>
        {critiqueResult.passed ? 'Quality check passed' : 'Quality issues found'}
        ({Math.round(critiqueResult.quality * 100)}%)
      </div>
    {/if}

    <!-- Row 5: Activity feed (last few entries) -->
    {#if reversedActivities.length > 0 && !isComplete}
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
    background: #a78bfa;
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
    background: #a78bfa;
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
    max-height: 140px;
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
  .ilp-loi-card { display: flex; align-items: center; gap: 6px; font-size: 0.73rem; padding: 3px 6px; border-radius: 4px; background: rgba(255,255,255,0.03); }
  .ilp-loi-active { background: rgba(251,191,36,0.08); }
  .ilp-loi-complete { opacity: 0.7; }
  .ilp-loi-dead { opacity: 0.4; text-decoration: line-through; }
  .ilp-loi-dot { width: 6px; height: 6px; border-radius: 50%; flex-shrink: 0; }
  .ilp-loi-question { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; color: var(--text-secondary); }
  .ilp-loi-stats { font-size: 0.6rem; color: var(--text-muted); flex-shrink: 0; }

  /* ── Working model (v2) ── */
  .ilp-wm { display: flex; align-items: center; gap: 8px; font-size: 0.65rem; }
  .ilp-wm-bar { flex: 1; height: 4px; background: var(--bg-tertiary); border-radius: 2px; overflow: hidden; }
  .ilp-wm-fill { height: 100%; background: #60a5fa; transition: width 0.5s ease; border-radius: 2px; }
  .ilp-wm-badge { color: var(--text-muted); }
  .ilp-wm-iter { color: var(--text-muted); opacity: 0.7; }

  /* ── Critique (v2) ── */
  .ilp-critique { font-size: 0.65rem; padding: 4px 8px; border-radius: 4px; }
  .ilp-critique-pass { background: rgba(52,211,153,0.1); color: #34d399; }
  .ilp-critique-fail { background: rgba(248,113,113,0.1); color: #f87171; }

  /* ── Complete state ── */
  .ilp-card--complete {
    border-color: rgba(63, 185, 80, 0.2);
  }
</style>
