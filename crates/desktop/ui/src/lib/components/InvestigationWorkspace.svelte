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

  // Starter questions
  const starters = [
    'What are the key claims about this topic and where do they come from?',
    'How do different sources frame this story differently?',
    'Trace the timeline of events and identify any contradictions',
  ];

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
          onToolCall(tool, _input) {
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

  function handleStarterClick(starter: string) {
    query = starter;
    handleSubmit();
  }
</script>

<div class="iw">
  <div class="iw-main">
    <!-- ── Top bar: depth selector ── -->
    <div class="iw-topbar">
      <div class="iw-topbar-left">
        <span class="iw-mode-badge">
          <span class="iw-mode-icon">🔍</span>
          Investigation
        </span>
      </div>
      <div class="iw-topbar-right">
        {#if isInvestigating}
          <button class="iw-cancel-btn" onclick={handleCancel}>
            <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor">
              <rect x="6" y="6" width="12" height="12" rx="2"/>
            </svg>
            Cancel
          </button>
        {/if}
      </div>
    </div>

    {#if !result && !isInvestigating}
      <!-- ── Empty state ── -->
      <div class="iw-empty">
        <div class="iw-empty-inner">
          <div class="iw-empty-header">
            <h1 class="iw-headline">What do you want to investigate?</h1>
            <p class="iw-sub">Trace claims to sources, detect narrative framing, and surface contradictions.</p>
          </div>

          <div class="iw-depth-section">
            <span class="iw-depth-label">Investigation depth</span>
            <DepthSelector {depth} onDepthChange={(d) => depth = d} />
          </div>

          <div class="iw-input-wrap">
            <textarea
              bind:value={query}
              onkeydown={handleKeydown}
              placeholder="Enter your investigation question..."
              rows="3"
              disabled={isInvestigating}
            ></textarea>
            <div class="iw-input-footer">
              <div style="flex:1"></div>
              <button class="iw-submit" onclick={handleSubmit} disabled={isInvestigating || !query.trim()} aria-label="Start investigation">
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                  <circle cx="12" cy="12" r="10"/>
                  <path d="M12 16v-4"/>
                  <path d="M12 8h.01"/>
                </svg>
              </button>
            </div>
          </div>

          <div class="iw-starters">
            {#each starters as starter}
              <button onclick={() => handleStarterClick(starter)}>
                {starter}
              </button>
            {/each}
          </div>
        </div>
      </div>
    {:else if isInvestigating}
      <!-- ── In progress state ── -->
      <div class="iw-progress-container">
        <InvestigationProgress
          {currentPhase}
          {sourcesFound}
          {claimsExtracted}
          {currentTool}
        />

        <div class="iw-current-query">
          <span class="iw-query-label">Investigating:</span>
          <p class="iw-query-text">{query}</p>
        </div>
      </div>
    {:else if error}
      <!-- ── Error state ── -->
      <div class="iw-error">
        <div class="iw-error-icon">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="10"/>
            <line x1="12" y1="8" x2="12" y2="12"/>
            <line x1="12" y1="16" x2="12.01" y2="16"/>
          </svg>
        </div>
        <h3 class="iw-error-title">Investigation failed</h3>
        <p class="iw-error-message">{error}</p>
        <button class="iw-retry-btn" onclick={() => { error = null; handleSubmit(); }}>
          Try again
        </button>
      </div>
    {:else if result}
      <!-- ── Complete state ── -->
      <div class="iw-complete">
        <div class="iw-tabs">
          <button
            class="iw-tab"
            class:active={activeTab === 'summary'}
            onclick={() => activeTab = 'summary'}
          >
            Summary
          </button>
          <button
            class="iw-tab"
            class:active={activeTab === 'claims'}
            onclick={() => activeTab = 'claims'}
          >
            Claims ({result.claims.length})
          </button>
          <button
            class="iw-tab"
            class:active={activeTab === 'sources'}
            onclick={() => activeTab = 'sources'}
          >
            Sources ({result.sources.length})
          </button>
          <button
            class="iw-tab"
            class:active={activeTab === 'narratives'}
            onclick={() => activeTab = 'narratives'}
          >
            Narratives ({result.narratives.length})
          </button>
          <button
            class="iw-tab"
            class:active={activeTab === 'timeline'}
            onclick={() => activeTab = 'timeline'}
          >
            Timeline ({result.timeline.length})
          </button>
        </div>

        <div class="iw-tab-content">
          {#if activeTab === 'summary'}
            <div class="iw-summary">
              <div class="iw-summary-header">
                <h2 class="iw-summary-title">Executive Summary</h2>
                <span class="iw-summary-meta">
                  {result.depth} · {result.sources.length} sources · {result.claims.length} claims
                </span>
              </div>
              <div class="iw-summary-text">
                {result.summary}
              </div>

              {#if result.gaps.length > 0}
                <div class="iw-gaps">
                  <h3 class="iw-gaps-title">Gaps & Open Questions</h3>
                  <ul class="iw-gaps-list">
                    {#each result.gaps as gap}
                      <li>{gap}</li>
                    {/each}
                  </ul>
                </div>
              {/if}

              {#if result.follow_up_questions.length > 0}
                <div class="iw-followups">
                  <h3 class="iw-followups-title">Suggested Follow-ups</h3>
                  <div class="iw-followups-list">
                    {#each result.follow_up_questions as question}
                      <button
                        class="iw-followup-btn"
                        onclick={() => { query = question; handleSubmit(); }}
                      >
                        {question}
                      </button>
                    {/each}
                  </div>
                </div>
              {/if}
            </div>
          {:else if activeTab === 'claims'}
            <div class="iw-claims">
              {#each result.claims as claim}
                <div class="iw-claim" class:verified={claim.status === 'verified'} class:disputed={claim.status === 'disputed'} class:unverified={claim.status === 'unverified'} class:opinion={claim.status === 'opinion'}>
                  <div class="iw-claim-header">
                    <span class="iw-claim-status">{claim.status}</span>
                    <span class="iw-claim-confidence">{Math.round(claim.confidence * 100)}% confidence</span>
                  </div>
                  <p class="iw-claim-text">{claim.text}</p>
                  {#if claim.reasoning}
                    <p class="iw-claim-reasoning">{claim.reasoning}</p>
                  {/if}
                  {#if claim.evidence_chain.length > 0}
                    <div class="iw-claim-evidence">
                      <span class="iw-evidence-label">Evidence:</span>
                      {#each claim.evidence_chain as link}
                        <div class="iw-evidence-link" class:supports={link.relationship === 'supports'} class:contradicts={link.relationship === 'contradicts'} class:qualifies={link.relationship === 'qualifies'}>
                          <span class="iw-evidence-rel">{link.relationship}</span>
                          <span class="iw-evidence-source">{link.source_title}</span>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          {:else if activeTab === 'sources'}
            <div class="iw-sources">
              {#each result.sources as source, i}
                <a href={source.url} target="_blank" rel="noopener" class="iw-source">
                  <span class="iw-source-idx">{i + 1}</span>
                  <div class="iw-source-info">
                    <span class="iw-source-name">{source.title}</span>
                    <div class="iw-source-meta">
                      <span class="iw-source-type">{source.source_type}</span>
                      {#if source.is_primary}
                        <span class="iw-source-primary">primary</span>
                      {/if}
                    </div>
                  </div>
                </a>
              {/each}
            </div>
          {:else if activeTab === 'narratives'}
            <div class="iw-narratives">
              {#each result.narratives as narrative}
                <div class="iw-narrative">
                  <h3 class="iw-narrative-label">{narrative.label}</h3>
                  {#if narrative.emphasis.length > 0}
                    <div class="iw-narrative-section">
                      <span class="iw-narrative-section-label">Emphasis:</span>
                      <ul class="iw-narrative-list">
                        {#each narrative.emphasis as item}
                          <li>{item}</li>
                        {/each}
                      </ul>
                    </div>
                  {/if}
                  {#if narrative.omissions.length > 0}
                    <div class="iw-narrative-section">
                      <span class="iw-narrative-section-label">Omissions:</span>
                      <ul class="iw-narrative-list">
                        {#each narrative.omissions as item}
                          <li>{item}</li>
                        {/each}
                      </ul>
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
          {:else if activeTab === 'timeline'}
            <div class="iw-timeline">
              {#each result.timeline as event}
                <div class="iw-timeline-event">
                  <div class="iw-timeline-date">
                    <span class="iw-timeline-date-value">{event.date}</span>
                    <span class="iw-timeline-date-precision">{event.date_precision}</span>
                  </div>
                  <div class="iw-timeline-content">
                    <p class="iw-timeline-desc">{event.description}</p>
                    <div class="iw-timeline-sources">
                      {#each event.source_urls as url}
                        <a href={url} target="_blank" rel="noopener" class="iw-timeline-source-link">source</a>
                      {/each}
                    </div>
                    {#if event.conflicting_dates && event.conflicting_dates.length > 0}
                      <div class="iw-timeline-conflict">
                        <span class="iw-conflict-label">Conflicting dates:</span>
                        {#each event.conflicting_dates as conflict}
                          <span class="iw-conflict-date">{conflict.date}</span>
                        {/each}
                      </div>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  /* ── Layout shell ── */
  .iw {
    display: flex;
    height: 100%;
    overflow: hidden;
  }

  .iw-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow: hidden;
  }

  /* ── Top bar ── */
  .iw-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 16px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
    gap: 12px;
    height: var(--header-height, 48px);
    background: var(--bg-primary);
  }

  .iw-topbar-left {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .iw-topbar-right {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .iw-mode-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--accent-primary);
    background: rgba(122, 184, 230, 0.12);
    padding: 4px 10px;
    border-radius: 4px;
  }

  .iw-mode-icon {
    font-size: 0.85rem;
    line-height: 1;
  }

  .iw-cancel-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    border: none;
    border-radius: 6px;
    background: rgba(224, 109, 95, 0.15);
    color: var(--accent-danger);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.12s;
  }

  .iw-cancel-btn:hover {
    background: rgba(224, 109, 95, 0.25);
  }

  /* ── Empty state ── */
  .iw-empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
    overflow-y: auto;
  }

  .iw-empty-inner {
    width: 100%;
    max-width: 640px;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .iw-empty-header {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .iw-headline {
    font-family: var(--font-serif, Georgia, serif);
    font-size: 1.5rem;
    font-weight: 600;
    line-height: 1.25;
    color: var(--text-primary);
    margin: 0;
  }

  .iw-sub {
    font-size: 0.875rem;
    color: var(--text-tertiary);
    margin: 0;
    line-height: 1.5;
  }

  .iw-depth-section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .iw-depth-label {
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-tertiary);
  }

  /* ── Input ── */
  .iw-input-wrap {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    overflow: hidden;
    transition: border-color 0.15s;
  }

  .iw-input-wrap:focus-within {
    border-color: var(--glass-border-hover);
    box-shadow: 0 0 0 1px var(--glass-border-hover);
  }

  .iw-input-wrap textarea {
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 0.9rem;
    line-height: 1.6;
    resize: none;
    outline: none;
    padding: 14px 16px 8px;
    font-family: inherit;
  }

  .iw-input-wrap textarea::placeholder {
    color: var(--text-muted);
  }

  .iw-input-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding: 6px 8px 8px;
    gap: 8px;
  }

  .iw-submit {
    width: 36px;
    height: 36px;
    border: none;
    border-radius: 8px;
    background: var(--accent-primary);
    color: var(--bg-primary);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition: opacity 0.15s, background 0.15s;
    padding: 0;
  }

  .iw-submit:hover:not(:disabled) {
    background: var(--accent-primary-hover);
  }

  .iw-submit:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  /* ── Starters ── */
  .iw-starters {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .iw-starters button {
    padding: 8px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.8rem;
    cursor: pointer;
    transition: all 0.12s;
    text-align: left;
  }

  .iw-starters button:hover {
    border-color: var(--accent-primary);
    color: var(--text-primary);
    background: rgba(122, 184, 230, 0.04);
  }

  /* ── Progress state ── */
  .iw-progress-container {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 24px;
    gap: 24px;
    overflow-y: auto;
  }

  .iw-current-query {
    display: flex;
    flex-direction: column;
    gap: 4px;
    max-width: 600px;
    text-align: center;
  }

  .iw-query-label {
    font-size: 0.68rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .iw-query-text {
    font-size: 1rem;
    color: var(--text-primary);
    margin: 0;
    line-height: 1.5;
  }

  /* ── Error state ── */
  .iw-error {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 24px;
    gap: 12px;
  }

  .iw-error-icon {
    color: var(--accent-danger);
  }

  .iw-error-title {
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .iw-error-message {
    font-size: 0.875rem;
    color: var(--text-tertiary);
    margin: 0;
    text-align: center;
    max-width: 400px;
  }

  .iw-retry-btn {
    margin-top: 8px;
    padding: 8px 16px;
    border: 1px solid var(--accent-primary);
    border-radius: 6px;
    background: transparent;
    color: var(--accent-primary);
    font-size: 0.8rem;
    cursor: pointer;
    transition: all 0.12s;
  }

  .iw-retry-btn:hover {
    background: rgba(122, 184, 230, 0.1);
  }

  /* ── Complete state ── */
  .iw-complete {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }

  .iw-tabs {
    display: flex;
    gap: 2px;
    padding: 8px 16px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
    overflow-x: auto;
  }

  .iw-tab {
    padding: 8px 14px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-tertiary);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.15s;
    white-space: nowrap;
  }

  .iw-tab:hover {
    color: var(--text-secondary);
    background: var(--bg-hover);
  }

  .iw-tab.active {
    background: rgba(122, 184, 230, 0.12);
    color: var(--accent-primary);
    font-weight: 500;
  }

  .iw-tab-content {
    flex: 1;
    overflow-y: auto;
    padding: 20px 24px;
  }

  /* ── Summary tab ── */
  .iw-summary {
    max-width: 800px;
  }

  .iw-summary-header {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin-bottom: 20px;
  }

  .iw-summary-title {
    font-size: 1.1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .iw-summary-meta {
    font-size: 0.75rem;
    color: var(--text-muted);
  }

  .iw-summary-text {
    font-size: 0.9rem;
    line-height: 1.75;
    color: var(--text-secondary);
    margin-bottom: 24px;
  }

  .iw-gaps,
  .iw-followups {
    margin-top: 20px;
    padding-top: 16px;
    border-top: 1px solid var(--glass-border);
  }

  .iw-gaps-title,
  .iw-followups-title {
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 10px;
  }

  .iw-gaps-list {
    margin: 0;
    padding-left: 20px;
    font-size: 0.85rem;
    color: var(--text-secondary);
    line-height: 1.6;
  }

  .iw-gaps-list li + li {
    margin-top: 6px;
  }

  .iw-followups-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .iw-followup-btn {
    padding: 10px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-secondary);
    color: var(--text-secondary);
    font-size: 0.8rem;
    cursor: pointer;
    transition: all 0.12s;
    text-align: left;
  }

  .iw-followup-btn:hover {
    border-color: var(--accent-primary);
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  /* ── Claims tab ── */
  .iw-claims {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 800px;
  }

  .iw-claim {
    padding: 16px;
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    background: var(--bg-secondary);
  }

  .iw-claim.verified {
    border-left: 3px solid var(--accent-success);
  }

  .iw-claim.disputed {
    border-left: 3px solid var(--accent-danger);
  }

  .iw-claim.unverified {
    border-left: 3px solid var(--accent-warning);
  }

  .iw-claim.opinion {
    border-left: 3px solid var(--text-muted);
  }

  .iw-claim-header {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }

  .iw-claim-status {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 3px 8px;
    border-radius: 4px;
  }

  .iw-claim.verified .iw-claim-status {
    background: rgba(63, 185, 80, 0.15);
    color: var(--accent-success);
  }

  .iw-claim.disputed .iw-claim-status {
    background: rgba(224, 109, 95, 0.15);
    color: var(--accent-danger);
  }

  .iw-claim.unverified .iw-claim-status {
    background: rgba(227, 177, 91, 0.15);
    color: var(--accent-warning);
  }

  .iw-claim.opinion .iw-claim-status {
    background: rgba(114, 121, 154, 0.15);
    color: var(--text-muted);
  }

  .iw-claim-confidence {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .iw-claim-text {
    font-size: 0.9rem;
    color: var(--text-primary);
    line-height: 1.6;
    margin: 0 0 8px;
  }

  .iw-claim-reasoning {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    line-height: 1.5;
    margin: 0 0 12px;
    font-style: italic;
  }

  .iw-claim-evidence {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .iw-evidence-label {
    font-size: 0.7rem;
    color: var(--text-muted);
    margin-right: 4px;
  }

  .iw-evidence-link {
    display: inline-flex;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 4px;
    font-size: 0.7rem;
    background: var(--bg-tertiary);
  }

  .iw-evidence-link.supports {
    border-left: 2px solid var(--accent-success);
  }

  .iw-evidence-link.contradicts {
    border-left: 2px solid var(--accent-danger);
  }

  .iw-evidence-link.qualifies {
    border-left: 2px solid var(--accent-warning);
  }

  .iw-evidence-rel {
    font-weight: 600;
    text-transform: capitalize;
  }

  .iw-evidence-source {
    color: var(--text-tertiary);
  }

  /* ── Sources tab ── */
  .iw-sources {
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-width: 600px;
  }

  .iw-source {
    display: flex;
    gap: 12px;
    padding: 12px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-secondary);
    text-decoration: none;
    transition: all 0.12s;
    align-items: flex-start;
  }

  .iw-source:hover {
    border-color: var(--glass-border-hover);
    background: var(--bg-hover);
  }

  .iw-source-idx {
    width: 24px;
    height: 24px;
    border-radius: 6px;
    background: rgba(122, 184, 230, 0.1);
    color: var(--accent-primary);
    font-size: 0.7rem;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .iw-source-info {
    flex: 1;
    min-width: 0;
  }

  .iw-source-name {
    font-size: 0.85rem;
    color: var(--text-primary);
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    line-height: 1.3;
  }

  .iw-source-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 4px;
  }

  .iw-source-type {
    font-size: 0.65rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
  }

  .iw-source-primary {
    font-size: 0.65rem;
    font-weight: 600;
    color: var(--provenance-high);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  /* ── Narratives tab ── */
  .iw-narratives {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 800px;
  }

  .iw-narrative {
    padding: 16px;
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    background: var(--bg-secondary);
  }

  .iw-narrative-label {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 12px;
  }

  .iw-narrative-section {
    margin-bottom: 10px;
  }

  .iw-narrative-section:last-child {
    margin-bottom: 0;
  }

  .iw-narrative-section-label {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    display: block;
    margin-bottom: 6px;
  }

  .iw-narrative-list {
    margin: 0;
    padding-left: 18px;
    font-size: 0.85rem;
    color: var(--text-secondary);
    line-height: 1.6;
  }

  .iw-narrative-list li + li {
    margin-top: 4px;
  }

  /* ── Timeline tab ── */
  .iw-timeline {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 700px;
  }

  .iw-timeline-event {
    display: flex;
    gap: 16px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--glass-border);
  }

  .iw-timeline-event:last-child {
    border-bottom: none;
  }

  .iw-timeline-date {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 80px;
    flex-shrink: 0;
  }

  .iw-timeline-date-value {
    font-size: 0.85rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .iw-timeline-date-precision {
    font-size: 0.65rem;
    color: var(--text-muted);
    text-transform: capitalize;
  }

  .iw-timeline-content {
    flex: 1;
  }

  .iw-timeline-desc {
    font-size: 0.9rem;
    color: var(--text-secondary);
    line-height: 1.5;
    margin: 0 0 8px;
  }

  .iw-timeline-sources {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .iw-timeline-source-link {
    font-size: 0.7rem;
    color: var(--accent-primary);
    text-decoration: none;
    padding: 2px 6px;
    background: rgba(122, 184, 230, 0.08);
    border-radius: 3px;
  }

  .iw-timeline-source-link:hover {
    background: rgba(122, 184, 230, 0.15);
  }

  .iw-timeline-conflict {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-top: 8px;
    font-size: 0.75rem;
  }

  .iw-conflict-label {
    color: var(--accent-danger);
  }

  .iw-conflict-date {
    padding: 2px 6px;
    background: rgba(224, 109, 95, 0.1);
    border-radius: 3px;
    color: var(--accent-danger);
  }

  /* ── Responsive ── */
  @media (max-width: 768px) {
    .iw-tabs {
      padding: 8px 12px;
    }

    .iw-tab {
      padding: 6px 10px;
      font-size: 0.7rem;
    }

    .iw-tab-content {
      padding: 16px;
    }

    .iw-headline {
      font-size: 1.3rem;
    }

    .iw-starters {
      flex-direction: column;
    }
  }
</style>
