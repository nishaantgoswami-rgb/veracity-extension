<script lang="ts">
  import type { InvestigationPhase } from '../types/investigation';

  interface ActivityEntry {
    id: number;
    kind: 'search' | 'read' | 'extract' | 'graph' | 'crossref' | 'source' | 'claim' | 'phase' | 'delegate' | 'thinking';
    message: string;
    detail?: string;
    ts: number;
  }

  interface Props {
    currentPhase: InvestigationPhase;
    sourcesFound: number;
    claimsExtracted: number;
    activities: ActivityEntry[];
    sourcePreviews: Array<{ url: string; title: string }>;
    claimPreviews: Array<{ text: string }>;
    investigationQuery: string;
  }

  let {
    currentPhase,
    sourcesFound,
    claimsExtracted,
    activities,
    sourcePreviews,
    claimPreviews,
  }: Props = $props();

  // Reversed activities — newest at top
  let reversedActivities = $derived([...activities].reverse());

  // Latest activity for the "current action" display
  let latestAction = $derived(reversedActivities[0] ?? null);

  // Elapsed time
  let startTime = $state(Date.now());
  let elapsed = $state(0);

  $effect(() => {
    startTime = Date.now();
    const interval = setInterval(() => {
      elapsed = Math.floor((Date.now() - startTime) / 1000);
    }, 1000);
    return () => clearInterval(interval);
  });

  function formatElapsed(s: number): string {
    const m = Math.floor(s / 60);
    const sec = s % 60;
    return m > 0 ? `${m}m ${sec}s` : `${sec}s`;
  }

  // Icon for activity kinds
  const KIND_ICONS: Record<string, string> = {
    search: 'M21 21l-6-6m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0z',
    read: 'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6',
    extract: 'M9 5l7 7-7 7',
    graph: 'M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm0 4a2 2 0 1 1 0 4 2 2 0 0 1 0-4zm-4 8a2 2 0 1 1 0 4 2 2 0 0 1 0-4zm8 0a2 2 0 1 1 0 4 2 2 0 0 1 0-4z',
    crossref: 'M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01',
    source: 'M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z',
    claim: 'M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 1 1 7.072 0l-.548.547A3.374 3.374 0 0 0 14 18.469V19a2 2 0 1 1-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z',
    phase: 'M13 10V3L4 14h7v7l9-11h-7z',
    delegate: 'M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75',
    thinking: 'M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z',
  };

  function hostname(url: string): string {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; }
  }
</script>

<div class="ip">
  <!-- Status header -->
  <div class="ip-header">
    <div class="ip-status">
      <div class="ip-pulse" class:synthesizing={currentPhase === 'synthesizing'}></div>
      <span class="ip-status-label">
        {#if currentPhase === 'synthesizing'}
          Synthesizing findings
        {:else}
          Investigating
        {/if}
      </span>
      <span class="ip-elapsed">{formatElapsed(elapsed)}</span>
    </div>

    <!-- Stats -->
    <div class="ip-stats">
      <div class="ip-stat" class:active={sourcesFound > 0}>
        <span class="ip-stat-num">{sourcesFound}</span>
        <span class="ip-stat-label">sources</span>
      </div>
      <span class="ip-stat-sep">&middot;</span>
      <div class="ip-stat" class:active={claimsExtracted > 0}>
        <span class="ip-stat-num">{claimsExtracted}</span>
        <span class="ip-stat-label">claims</span>
      </div>
      <span class="ip-stat-sep">&middot;</span>
      <div class="ip-stat" class:active={activities.length > 0}>
        <span class="ip-stat-num">{activities.length}</span>
        <span class="ip-stat-label">actions</span>
      </div>
    </div>
  </div>

  <!-- Current action -->
  {#if latestAction}
    <div class="ip-current">
      <div class="ip-current-icon ip-kind-{latestAction.kind}">
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <path d={KIND_ICONS[latestAction.kind] ?? KIND_ICONS.phase}/>
        </svg>
      </div>
      <span class="ip-current-msg">{latestAction.message}</span>
    </div>
  {/if}

  <!-- Main content -->
  <div class="ip-body">
    <!-- Activity feed -->
    <div class="ip-feed">
      <div class="ip-feed-header">
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
          <polyline points="22 12 18 12 15 21 9 3 6 12 2 12"/>
        </svg>
        Activity
      </div>
      {#each reversedActivities as entry (entry.id)}
        <div class="ip-entry ip-entry-{entry.kind}">
          <div class="ip-entry-icon">
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d={KIND_ICONS[entry.kind] ?? KIND_ICONS.phase}/>
            </svg>
          </div>
          <span class="ip-entry-msg">{entry.message}</span>
        </div>
      {/each}
      {#if activities.length === 0}
        <div class="ip-entry ip-entry-phase">
          <div class="ip-entry-icon">
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
              <path d={KIND_ICONS.thinking}/>
            </svg>
          </div>
          <span class="ip-entry-msg">Building working model...</span>
        </div>
      {/if}
    </div>

    <!-- Findings panel -->
    <div class="ip-findings">
      <!-- Source previews -->
      {#if sourcePreviews.length > 0}
        <div class="ip-section">
          <span class="ip-section-label">Sources Found</span>
          <div class="ip-preview-list">
            {#each sourcePreviews.slice(-6) as src}
              <div class="ip-source-card">
                <span class="ip-source-title">{src.title}</span>
                <span class="ip-source-domain">{hostname(src.url)}</span>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      <!-- Claim previews -->
      {#if claimPreviews.length > 0}
        <div class="ip-section">
          <span class="ip-section-label">Claims Identified</span>
          <div class="ip-preview-list">
            {#each claimPreviews.slice(-4) as claim}
              <div class="ip-claim-card">
                <span class="ip-claim-text">{claim.text}</span>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      {#if sourcePreviews.length === 0 && claimPreviews.length === 0}
        <div class="ip-empty-findings">
          <span>Findings will appear here as the investigation progresses</span>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .ip {
    display: flex;
    flex-direction: column;
    gap: 12px;
    width: 100%;
    max-width: 960px;
    flex: 1;
    min-height: 0;
  }

  /* ── Status header ── */
  .ip-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 4px;
  }

  .ip-status {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .ip-pulse {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent-primary);
    animation: ip-pulse 2s ease-in-out infinite;
    flex-shrink: 0;
  }

  .ip-pulse.synthesizing {
    background: var(--accent-primary);
    animation: ip-pulse-synth 1.2s ease-in-out infinite;
  }

  @keyframes ip-pulse {
    0%, 100% { opacity: 0.4; box-shadow: 0 0 4px color-mix(in srgb, var(--text-primary) 20%, transparent); }
    50% { opacity: 1; box-shadow: 0 0 12px color-mix(in srgb, var(--text-primary) 50%, transparent); }
  }

  @keyframes ip-pulse-synth {
    0%, 100% { opacity: 0.4; box-shadow: 0 0 4px color-mix(in srgb, var(--accent-primary) 20%, transparent); }
    50% { opacity: 1; box-shadow: 0 0 12px color-mix(in srgb, var(--accent-primary) 50%, transparent); }
  }

  .ip-status-label {
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .ip-elapsed {
    font-size: 0.7rem;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
  }

  .ip-stats {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .ip-stat {
    display: flex;
    align-items: baseline;
    gap: 4px;
  }

  .ip-stat-num {
    font-size: 0.85rem;
    font-weight: 700;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    transition: color 0.3s;
  }

  .ip-stat.active .ip-stat-num {
    color: var(--accent-primary);
  }

  .ip-stat-label {
    font-size: 0.65rem;
    color: var(--text-muted);
  }

  .ip-stat-sep {
    color: var(--glass-border);
    font-size: 0.7rem;
  }

  /* ── Current action ── */
  .ip-current {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 12px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    animation: ip-fade-in 0.3s ease-out;
  }

  @keyframes ip-fade-in {
    from { opacity: 0; transform: translateY(-4px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .ip-current-icon {
    width: 22px;
    height: 22px;
    border-radius: 5px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .ip-kind-search { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 12%, transparent); }
  .ip-kind-read { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 12%, transparent); }
  .ip-kind-extract { color: var(--accent-warning); background: color-mix(in srgb, var(--accent-warning) 12%, transparent); }
  .ip-kind-graph { color: var(--accent-success); background: color-mix(in srgb, var(--accent-success) 12%, transparent); }
  .ip-kind-crossref { color: var(--source-government); background: color-mix(in srgb, var(--source-government) 12%, transparent); }
  .ip-kind-source { color: var(--accent-success); background: color-mix(in srgb, var(--accent-success) 12%, transparent); }
  .ip-kind-claim { color: var(--accent-warning); background: color-mix(in srgb, var(--accent-warning) 12%, transparent); }
  .ip-kind-phase { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 12%, transparent); }
  .ip-kind-delegate { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 12%, transparent); }
  .ip-kind-thinking { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 12%, transparent); }

  .ip-current-msg {
    font-size: 0.78rem;
    color: var(--text-secondary);
    line-height: 1.4;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  /* ── Body: feed + findings ── */
  .ip-body {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    flex: 1;
    min-height: 0;
  }

  /* ── Activity feed ── */
  .ip-feed {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 12px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    overflow-y: auto;
    max-height: 400px;
  }

  .ip-feed-header {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.68rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    padding-bottom: 8px;
    margin-bottom: 4px;
    border-bottom: 1px solid var(--glass-border);
    position: sticky;
    top: 0;
    background: var(--bg-secondary);
    z-index: 1;
  }

  .ip-feed-header svg {
    color: var(--accent-primary);
    animation: ip-pulse-line 1.5s ease-in-out infinite;
  }

  @keyframes ip-pulse-line {
    0%, 100% { opacity: 0.6; }
    50% { opacity: 1; }
  }

  .ip-entry {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 5px 8px;
    border-radius: 6px;
    animation: ip-slide-in 0.3s ease-out;
    transition: background 0.15s;
  }

  .ip-entry:hover {
    background: var(--bg-tertiary);
  }

  @keyframes ip-slide-in {
    from { opacity: 0; transform: translateY(8px); }
    to { opacity: 1; transform: translateY(0); }
  }

  .ip-entry-icon {
    width: 20px;
    height: 20px;
    border-radius: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    margin-top: 1px;
  }

  .ip-entry-search .ip-entry-icon { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 10%, transparent); }
  .ip-entry-read .ip-entry-icon { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 10%, transparent); }
  .ip-entry-extract .ip-entry-icon { color: var(--accent-warning); background: color-mix(in srgb, var(--accent-warning) 10%, transparent); }
  .ip-entry-graph .ip-entry-icon { color: var(--accent-success); background: color-mix(in srgb, var(--accent-success) 10%, transparent); }
  .ip-entry-crossref .ip-entry-icon { color: var(--source-government); background: color-mix(in srgb, var(--source-government) 10%, transparent); }
  .ip-entry-source .ip-entry-icon { color: var(--accent-success); background: color-mix(in srgb, var(--accent-success) 10%, transparent); }
  .ip-entry-claim .ip-entry-icon { color: var(--accent-warning); background: color-mix(in srgb, var(--accent-warning) 10%, transparent); }
  .ip-entry-phase .ip-entry-icon { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 10%, transparent); }
  .ip-entry-delegate .ip-entry-icon { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 10%, transparent); }
  .ip-entry-thinking .ip-entry-icon { color: var(--accent-primary); background: color-mix(in srgb, var(--accent-primary) 10%, transparent); }

  .ip-entry-msg {
    font-size: 0.76rem;
    color: var(--text-secondary);
    line-height: 1.5;
    min-width: 0;
  }

  .ip-entry-phase .ip-entry-msg {
    color: var(--accent-primary);
    font-weight: 500;
  }

  .ip-entry-delegate .ip-entry-msg {
    color: var(--accent-primary);
    font-weight: 500;
  }

  .ip-entry-source .ip-entry-msg {
    color: var(--accent-success);
  }

  .ip-entry-claim .ip-entry-msg {
    color: var(--accent-warning);
    font-style: italic;
  }

  /* ── Findings panel ── */
  .ip-findings {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 12px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    overflow-y: auto;
    max-height: 400px;
  }

  .ip-empty-findings {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    min-height: 80px;
  }

  .ip-empty-findings span {
    font-size: 0.72rem;
    color: var(--text-muted);
    text-align: center;
    line-height: 1.5;
  }

  /* ── Sections ── */
  .ip-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ip-section-label {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .ip-preview-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  /* ── Source preview cards ── */
  .ip-source-card {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--bg-tertiary);
    animation: ip-slide-in 0.3s ease-out;
    border-left: 2px solid var(--accent-success);
  }

  .ip-source-title {
    font-size: 0.75rem;
    color: var(--text-primary);
    line-height: 1.3;
    overflow: hidden;
    text-overflow: ellipsis;
    line-clamp: 2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .ip-source-domain {
    font-size: 0.65rem;
    color: var(--accent-primary);
  }

  /* ── Claim preview cards ── */
  .ip-claim-card {
    padding: 8px 10px;
    border-radius: 6px;
    background: var(--bg-tertiary);
    animation: ip-slide-in 0.3s ease-out;
    border-left: 2px solid var(--accent-warning);
  }

  .ip-claim-text {
    font-size: 0.75rem;
    color: var(--text-secondary);
    line-height: 1.4;
    font-style: italic;
    overflow: hidden;
    text-overflow: ellipsis;
    line-clamp: 2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  /* ── Responsive ── */
  @media (max-width: 768px) {
    .ip-body {
      grid-template-columns: 1fr;
    }

    .ip-header {
      flex-direction: column;
      align-items: flex-start;
      gap: 8px;
    }
  }
</style>
