<script lang="ts">
  import { marked } from 'marked';
  import type { ResultMessage as ResultMsg } from '../../types/inquiry';
  import { DEPTH_CONFIGS } from '../../types/investigation';
  import ClaimsPanel from './ClaimsPanel.svelte';
  import EvidenceBoard from './EvidenceBoard.svelte';
  import NarrativeMap from './NarrativeMap.svelte';
  import TimelineView from './TimelineView.svelte';
  import ProvenanceExplorer from './ProvenanceExplorer.svelte';
  import ProvenanceInsights from './ProvenanceInsights.svelte';
  import ProvenanceNodeDetail from './ProvenanceNodeDetail.svelte';
  import { traceProvenanceDAG } from '../../api/provenance';
  import type { ProvenanceDAG, ProvenanceNode } from '../../api/provenance';

  let { message, onFollowUp }: { message: ResultMsg; onFollowUp?: (query: string) => void } = $props();

  marked.setOptions({ breaks: true, gfm: true });

  function renderMarkdown(text: string): string {
    if (!text) return '';
    return marked.parse(text, { async: false }) as string;
  }

  let activeSection: string | null = $state(null);

  function toggleSection(name: string) {
    activeSection = activeSection === name ? null : name;
  }

  // ── Provenance state ──────────────────────────────────────────────────────
  let provenanceDAG = $state<ProvenanceDAG | null>(null);
  let provenanceLoading = $state(false);
  let provenanceError = $state<string | null>(null);
  let selectedProvenanceNode = $state<ProvenanceNode | null>(null);

  async function handleTraceProvenance(claimText: string, sourceUrls: string[]) {
    provenanceLoading = true;
    provenanceError = null;
    provenanceDAG = null;
    selectedProvenanceNode = null;
    // Open the provenance section
    activeSection = 'provenance';
    try {
      provenanceDAG = await traceProvenanceDAG({
        investigation_id: result.investigation_id,
        claim_id: crypto.randomUUID(),
        claim_text: claimText,
        source_urls: sourceUrls,
      });
    } catch (e) {
      provenanceError = e instanceof Error ? e.message : String(e);
    } finally {
      provenanceLoading = false;
    }
  }

  function handleProvenanceNodeClick(node: ProvenanceNode) {
    selectedProvenanceNode = node;
  }

  function handleInsightNodeClick(nodeId: string) {
    const node = provenanceDAG?.nodes.find(n => n.id === nodeId) ?? null;
    selectedProvenanceNode = node;
  }

  const result = $derived(message.result);
  const depthConfig = $derived(DEPTH_CONFIGS[result.depth]);

  const stats = $derived([
    { label: 'claims', count: result.claims.length },
    { label: 'sources', count: result.sources.length },
    { label: 'narratives', count: result.narratives.length },
    { label: 'timeline events', count: result.timeline.length },
  ]);

  const sections = $derived([
    { key: 'claims',      label: 'Claims',      count: result.claims.length },
    { key: 'sources',     label: 'Sources',     count: result.sources.length },
    { key: 'narratives',  label: 'Narratives',  count: result.narratives.length },
    { key: 'timeline',    label: 'Timeline',    count: result.timeline.length },
    { key: 'provenance',  label: 'Provenance',  count: -1 },
  ]);
</script>

<div class="rm-card">
  <!-- Header -->
  <div class="rm-header rm-reveal" style="--reveal-delay: 0s">
    <div class="rm-stats">
      {#each stats as stat, i}
        <span class="rm-stat">{stat.count} {stat.label}</span>
        {#if i < stats.length - 1}
          <span class="rm-dot">·</span>
        {/if}
      {/each}
    </div>
    <span class="rm-depth-badge" style="--depth-accent: {depthConfig.accent}">
      {depthConfig.icon} {depthConfig.label}
    </span>
  </div>

  <!-- Summary -->
  <div class="rm-summary rm-markdown rm-reveal" style="--reveal-delay: 0.15s">
    {@html renderMarkdown(result.summary)}
  </div>

  <!-- Accordion sections -->
  <div class="rm-accordion rm-reveal" style="--reveal-delay: 0.4s">
    {#each sections as section}
      {@const isProvenance = section.key === 'provenance'}
      {@const isEmpty = !isProvenance && section.count === 0}
      <div class="rm-section" class:rm-section--open={activeSection === section.key} class:rm-section--empty={isEmpty}>
        <button
          class="rm-section-toggle"
          onclick={() => toggleSection(section.key)}
          aria-expanded={activeSection === section.key}
          disabled={isEmpty}
        >
          <span class="rm-section-label">
            {section.label}
            {#if isProvenance}
              {#if provenanceLoading}
                <span class="rm-section-count rm-prov-loading">tracing…</span>
              {:else if provenanceDAG}
                <span class="rm-section-count">({provenanceDAG.nodes.length} nodes)</span>
              {:else}
                <span class="rm-section-count rm-prov-hint">select a claim</span>
              {/if}
            {:else}
              <span class="rm-section-count">({section.count})</span>
            {/if}
          </span>
          {#if !isEmpty}
            <svg class="rm-chevron" class:rm-chevron--open={activeSection === section.key} width="16" height="16" viewBox="0 0 16 16" fill="none">
              <path d="M4 6l4 4 4-4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
            </svg>
          {/if}
        </button>
        {#if isEmpty}
          <div class="rm-section-empty-state">
            {#if section.key === 'claims'}
              No claims extracted from this investigation.
            {:else if section.key === 'sources'}
              No sources found for this investigation.
            {:else if section.key === 'narratives'}
              No competing narratives identified.
            {:else if section.key === 'timeline'}
              No timeline events extracted.
            {/if}
          </div>
        {:else if activeSection === section.key}
          <div class="rm-section-body">
            {#if section.key === 'claims'}
              <ClaimsPanel claims={result.claims} onTraceProvenance={handleTraceProvenance} />
            {:else if section.key === 'sources'}
              <EvidenceBoard sources={result.sources} />
            {:else if section.key === 'narratives'}
              <NarrativeMap narratives={result.narratives} />
            {:else if section.key === 'timeline'}
              <TimelineView events={result.timeline} />
            {:else if section.key === 'provenance'}
              <div class="rm-provenance-wrap">
                {#if provenanceError}
                  <div class="rm-prov-error">{provenanceError}</div>
                {:else}
                  <ProvenanceInsights
                    dag={provenanceDAG}
                    onInsightClick={handleInsightNodeClick}
                  />
                  <div class="rm-prov-graph">
                    <ProvenanceExplorer
                      dag={provenanceDAG}
                      loading={provenanceLoading}
                      onNodeClick={handleProvenanceNodeClick}
                    />
                    <ProvenanceNodeDetail
                      node={selectedProvenanceNode}
                      convergence={provenanceDAG?.convergence_points.find(cp => cp.node_id === selectedProvenanceNode?.id) ?? null}
                      isDeadEnd={!!(selectedProvenanceNode && provenanceDAG?.dead_ends.includes(selectedProvenanceNode.id))}
                      onClose={() => selectedProvenanceNode = null}
                    />
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/each}
  </div>

  <!-- Gaps -->
  {#if result.gaps.length > 0}
    <div class="rm-gaps rm-reveal" style="--reveal-delay: 0.55s">
      <h4 class="rm-gaps-title">Open Questions</h4>
      <ul class="rm-gaps-list">
        {#each result.gaps as gap}
          <li class="rm-gaps-item">{gap}</li>
        {/each}
      </ul>
    </div>
  {/if}

  <!-- Follow-up questions -->
  {#if result.follow_up_questions.length > 0}
    <div class="rm-followups rm-reveal" style="--reveal-delay: 0.7s">
      {#each result.follow_up_questions as question, i}
        <button class="rm-followup-pill rm-pill-reveal" style="--pill-delay: {0.75 + i * 0.06}s" onclick={() => onFollowUp?.(question)}>
          {question}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  /* ── Staggered reveal animations ── */
  .rm-reveal {
    opacity: 0;
    transform: translateY(12px);
    animation: rm-flow-in 0.5s ease-out forwards;
    animation-delay: var(--reveal-delay, 0s);
  }

  .rm-pill-reveal {
    opacity: 0;
    animation: rm-pill-in 0.35s ease-out forwards;
    animation-delay: var(--pill-delay, 0s);
  }

  @keyframes rm-flow-in {
    from { opacity: 0; transform: translateY(12px); }
    to { opacity: 1; transform: translateY(0); }
  }

  @keyframes rm-pill-in {
    from { opacity: 0; transform: scale(0.9); }
    to { opacity: 1; transform: scale(1); }
  }

  .rm-card {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 20px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    color: var(--text-primary);
  }

  /* Header */
  .rm-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }

  .rm-stats {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .rm-stat {
    font-size: 12px;
    color: var(--text-secondary);
  }

  .rm-dot {
    color: var(--text-muted);
    font-size: 12px;
  }

  .rm-depth-badge {
    font-size: 11px;
    font-weight: 600;
    color: var(--depth-accent, var(--accent-primary));
    background: color-mix(in srgb, var(--depth-accent, var(--accent-primary)) 12%, transparent);
    border: 1px solid color-mix(in srgb, var(--depth-accent, var(--accent-primary)) 30%, transparent);
    border-radius: 20px;
    padding: 3px 10px;
    white-space: nowrap;
  }

  /* Summary */
  .rm-summary {
    font-size: 14px;
    line-height: 1.65;
    color: var(--text-primary);
  }

  /* Markdown styles */
  .rm-markdown :global(p) {
    margin: 0 0 12px;
  }
  .rm-markdown :global(p:last-child) {
    margin-bottom: 0;
  }
  .rm-markdown :global(h1),
  .rm-markdown :global(h2),
  .rm-markdown :global(h3),
  .rm-markdown :global(h4),
  .rm-markdown :global(h5) {
    color: var(--text-primary);
    font-weight: 600;
    margin: 16px 0 8px;
    line-height: 1.3;
  }
  .rm-markdown :global(h1) { font-size: 18px; }
  .rm-markdown :global(h2) { font-size: 16px; }
  .rm-markdown :global(h3) { font-size: 15px; }
  .rm-markdown :global(h4),
  .rm-markdown :global(h5) { font-size: 14px; }
  .rm-markdown :global(ul),
  .rm-markdown :global(ol) {
    padding-left: 20px;
    margin: 0 0 12px;
  }
  .rm-markdown :global(li) {
    margin-bottom: 4px;
  }
  .rm-markdown :global(strong) {
    color: var(--text-primary);
    font-weight: 600;
  }
  .rm-markdown :global(em) {
    font-style: italic;
  }
  .rm-markdown :global(code) {
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 12px;
    background: var(--glass-border-light);
    border-radius: 4px;
    padding: 1px 5px;
  }
  .rm-markdown :global(pre) {
    background: var(--glass-glow);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    padding: 12px 16px;
    overflow-x: auto;
    margin: 0 0 12px;
  }
  .rm-markdown :global(pre code) {
    background: none;
    padding: 0;
    font-size: 13px;
  }
  .rm-markdown :global(a) {
    color: var(--accent-primary);
    text-decoration: underline;
    text-decoration-color: color-mix(in srgb, var(--accent-primary) 40%, transparent);
  }
  .rm-markdown :global(a:hover) {
    text-decoration-color: var(--accent-primary);
  }
  .rm-markdown :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: 0 0 12px;
    font-size: 13px;
  }
  .rm-markdown :global(th),
  .rm-markdown :global(td) {
    padding: 6px 10px;
    border: 1px solid var(--glass-border);
    text-align: left;
  }
  .rm-markdown :global(th) {
    background: var(--bg-tertiary);
    font-weight: 600;
    color: var(--text-primary);
  }
  .rm-markdown :global(blockquote) {
    border-left: 3px solid var(--glass-border);
    padding-left: 12px;
    margin: 0 0 12px;
    color: var(--text-secondary);
    font-style: italic;
  }
  .rm-markdown :global(hr) {
    border: none;
    border-top: 1px solid var(--glass-border);
    margin: 16px 0;
  }

  /* Accordion */
  .rm-accordion {
    display: flex;
    flex-direction: column;
    gap: 4px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    overflow: hidden;
  }

  .rm-section {
    background: var(--bg-tertiary);
    border-bottom: 1px solid var(--glass-border);
  }

  .rm-section:last-child {
    border-bottom: none;
  }

  .rm-section-toggle {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    background: none;
    border: none;
    cursor: pointer;
    color: var(--text-primary);
    font-size: 13px;
    font-weight: 500;
    text-align: left;
    transition: background 0.15s ease;
  }

  .rm-section-toggle:hover {
    background: var(--glass-glow);
  }

  .rm-section--open .rm-section-toggle {
    background: var(--glass-border-light);
    color: var(--accent-primary);
  }

  .rm-section-label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .rm-section-count {
    color: var(--text-muted);
    font-weight: 400;
  }

  .rm-chevron {
    color: var(--text-tertiary);
    transition: transform 0.2s ease;
    flex-shrink: 0;
  }

  .rm-chevron--open {
    transform: rotate(180deg);
    color: var(--accent-primary);
  }

  .rm-section-body {
    border-top: 1px solid var(--glass-border);
  }

  .rm-section--empty .rm-section-toggle {
    cursor: default;
    opacity: 0.6;
  }

  .rm-section--empty .rm-section-toggle:hover {
    background: none;
  }

  .rm-section-empty-state {
    padding: 8px 14px 10px;
    font-size: 12px;
    color: var(--text-muted);
    font-style: italic;
  }

  /* Gaps */
  .rm-gaps {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .rm-gaps-title {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin: 0;
  }

  .rm-gaps-list {
    list-style: disc;
    padding-left: 20px;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .rm-gaps-item {
    font-size: 13px;
    color: var(--text-secondary);
    line-height: 1.5;
  }

  /* Provenance */
  .rm-provenance-wrap {
    display: flex;
    flex-direction: column;
    gap: 0;
  }

  .rm-prov-graph {
    position: relative;
    height: 420px;
    overflow: hidden;
  }

  .rm-prov-error {
    padding: 12px 14px;
    font-size: 12px;
    color: var(--accent-danger);
    background: color-mix(in srgb, var(--accent-danger) 10%, transparent);
    border-radius: 6px;
    margin: 12px;
  }

  .rm-prov-loading {
    font-style: italic;
    opacity: 0.7;
  }

  .rm-prov-hint {
    font-style: italic;
    opacity: 0.5;
  }

  /* Follow-ups */
  .rm-followups {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .rm-followup-pill {
    font-size: 12px;
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-primary) 25%, transparent);
    border-radius: 20px;
    padding: 5px 12px;
    cursor: pointer;
    transition: background 0.15s ease, border-color 0.15s ease;
    text-align: left;
    line-height: 1.4;
  }

  .rm-followup-pill:hover {
    background: color-mix(in srgb, var(--accent-primary) 18%, transparent);
    border-color: color-mix(in srgb, var(--accent-primary) 45%, transparent);
  }
</style>
