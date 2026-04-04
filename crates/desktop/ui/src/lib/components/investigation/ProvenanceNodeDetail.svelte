<script lang="ts">
  // ── Types (mirrored from ProvenanceExplorer) ─────────────────
  interface ProvenanceNode {
    id: string;
    url: string;
    title: string;
    source_type: string;
    is_primary: boolean;
    published_date: string | null;
    depth: number;
    excerpt: string;
    credibility_indicators: Record<string, unknown>;
  }

  interface ConvergencePoint {
    node_id: string;
    incoming_paths: number;
    significance: string;
  }

  interface Props {
    node: ProvenanceNode | null;
    convergence?: ConvergencePoint | null;
    isDeadEnd?: boolean;
    onClose?: () => void;
    onTraceDeeper?: (nodeId: string) => void;
  }

  // ── Props ────────────────────────────────────────────────────
  let { node, convergence = null, isDeadEnd = false, onClose, onTraceDeeper }: Props = $props();

  // ── Source color mapping ─────────────────────────────────────
  const SOURCE_COLORS: Record<string, string> = {
    government: '#22c55e',
    academic: '#22c55e',
    data_repository: '#22c55e',
    wire_service: '#3b82f6',
    news: '#a3a3a3',
    press_release: '#a3a3a3',
    legal: '#a3a3a3',
    blog: '#f59e0b',
    opinion: '#f59e0b',
    social_media: '#ef4444',
    other: '#6b7280',
  };

  const SOURCE_LABELS: Record<string, string> = {
    government: 'Government', academic: 'Academic', data_repository: 'Data Repository',
    wire_service: 'Wire Service', news: 'News', press_release: 'Press Release',
    legal: 'Legal', blog: 'Blog', opinion: 'Opinion', social_media: 'Social Media', other: 'Other',
  };

  const SIGNIFICANCE_COLORS: Record<string, string> = {
    HIGH: 'var(--accent-danger)',
    MEDIUM: 'var(--accent-warning)',
    LOW: 'var(--text-muted)',
  };

  // ── Derived ──────────────────────────────────────────────────
  let nodeColor = $derived(node ? (SOURCE_COLORS[node.source_type] ?? '#6b7280') : '#6b7280');
  let sourceLabel = $derived(node ? (SOURCE_LABELS[node.source_type] ?? node.source_type) : '');
  let domain = $derived(node ? (() => { try { return new URL(node.url).hostname.replace(/^www\./, ''); } catch { return node.url; } })() : '');
  let indicators = $derived(node?.credibility_indicators ?? {});
  let visible = $derived(node !== null);

  function openUrl() {
    if (node?.url) window.open(node.url, '_blank', 'noopener,noreferrer');
  }
</script>

{#if visible && node}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="pnd-backdrop" onclick={onClose}></div>
  <aside class="pnd" aria-label="Node detail: {node.title}">
    <!-- Header -->
    <div class="pnd-header">
      <span class="pnd-dot" style="background: {nodeColor}"></span>
      <span class="pnd-source-label">{sourceLabel}</span>
      {#if node.is_primary}
        <span class="pnd-badge pnd-badge--primary">PRIMARY</span>
      {/if}
      <button class="pnd-close" onclick={onClose} aria-label="Close">✕</button>
    </div>

    <!-- Title -->
    <h2 class="pnd-title">{node.title}</h2>

    <!-- URL -->
    <a class="pnd-url" href={node.url} target="_blank" rel="noopener noreferrer">{domain}</a>

    <!-- Meta row -->
    <div class="pnd-meta">
      {#if node.published_date}
        <span class="pnd-meta-item">
          <span class="pnd-meta-label">Published</span>
          {node.published_date}
        </span>
      {/if}
      {#if indicators.author}
        <span class="pnd-meta-item">
          <span class="pnd-meta-label">Author</span>
          {indicators.author as string}
        </span>
      {/if}
      <span class="pnd-meta-item">
        <span class="pnd-meta-label">Depth</span>
        {node.depth} hop{node.depth !== 1 ? 's' : ''} from original claim
      </span>
    </div>

    <!-- Structural indicators -->
    {#if Object.keys(indicators).length > 0}
      <div class="pnd-indicators">
        {#if indicators.has_byline !== undefined}
          <span class="pnd-indicator" class:pnd-indicator--on={!!indicators.has_byline}>
            {indicators.has_byline ? '✓' : '✗'} Byline
          </span>
        {/if}
        {#if indicators.has_date !== undefined}
          <span class="pnd-indicator" class:pnd-indicator--on={!!indicators.has_date}>
            {indicators.has_date ? '✓' : '✗'} Date
          </span>
        {/if}
        {#if indicators.domain_type}
          <span class="pnd-indicator pnd-indicator--neutral">{indicators.domain_type as string}</span>
        {/if}
      </div>
    {/if}

    <!-- Excerpt -->
    {#if node.excerpt}
      <div class="pnd-section">
        <p class="pnd-section-label">Excerpt</p>
        <p class="pnd-excerpt">"{node.excerpt}"</p>
      </div>
    {/if}

    <!-- Convergence info -->
    {#if convergence}
      <div class="pnd-section pnd-convergence">
        <span class="pnd-convergence-badge" style="color: {SIGNIFICANCE_COLORS[convergence.significance] ?? 'var(--text-muted)'}">
          {convergence.significance}
        </span>
        <p class="pnd-convergence-text">
          {convergence.incoming_paths} article{convergence.incoming_paths !== 1 ? 's' : ''} trace back to this source
        </p>
      </div>
    {/if}

    <!-- Dead end warning -->
    {#if isDeadEnd}
      <div class="pnd-section pnd-dead-end">
        <span class="pnd-dead-icon">⚠</span>
        <p>Provenance chain ends here — no further citations found</p>
      </div>
    {/if}

    <!-- Actions -->
    <div class="pnd-actions">
      {#if !node.is_primary && !isDeadEnd && onTraceDeeper}
        <button class="pnd-btn pnd-btn--secondary" onclick={() => onTraceDeeper?.(node!.id)}>
          Trace Deeper
        </button>
      {/if}
      <button class="pnd-btn pnd-btn--primary" onclick={openUrl}>
        Open Source ↗
      </button>
    </div>
  </aside>
{/if}

<style>
  .pnd-backdrop {
    position: absolute;
    inset: 0;
    z-index: 9;
  }

  .pnd {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    width: 360px;
    max-width: 100%;
    z-index: 10;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 16px;
    background: var(--glass-bg-dark, rgba(8,8,8,0.92));
    border-left: 1px solid var(--glass-border, rgba(255,255,255,0.1));
    backdrop-filter: blur(14px);
    overflow-y: auto;
    animation: slide-in 0.2s ease-out;
  }

  @keyframes slide-in {
    from { transform: translateX(100%); opacity: 0; }
    to   { transform: translateX(0);    opacity: 1; }
  }

  /* Header */
  .pnd-header {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .pnd-dot {
    width: 8px; height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .pnd-source-label {
    font-size: 0.7rem;
    font-weight: 600;
    color: var(--text-tertiary, #8a8a8a);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    flex: 1;
  }

  .pnd-badge {
    font-size: 0.62rem;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 3px;
    letter-spacing: 0.05em;
  }

  .pnd-badge--primary {
    background: rgba(63,185,80,0.15);
    color: var(--provenance-high, #3fb950);
  }

  .pnd-close {
    background: none;
    border: none;
    color: var(--text-muted, #666);
    cursor: pointer;
    font-size: 0.9rem;
    padding: 2px 4px;
    line-height: 1;
    transition: color 0.15s;
  }

  .pnd-close:hover { color: var(--text-primary, #ececec); }

  /* Title & URL */
  .pnd-title {
    margin: 0;
    font-size: 0.9rem;
    font-weight: 600;
    color: var(--text-primary, #ececec);
    line-height: 1.4;
  }

  .pnd-url {
    font-size: 0.75rem;
    color: var(--text-tertiary, #8a8a8a);
    text-decoration: none;
    word-break: break-all;
    transition: color 0.15s;
  }

  .pnd-url:hover { color: var(--text-secondary, #b4b4b4); text-decoration: underline; }

  /* Meta */
  .pnd-meta {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    background: var(--bg-secondary, #181818);
    border-radius: 6px;
    border: 1px solid var(--border-subtle, rgba(255,255,255,0.06));
  }

  .pnd-meta-item {
    font-size: 0.75rem;
    color: var(--text-secondary, #b4b4b4);
    display: flex;
    gap: 6px;
  }

  .pnd-meta-label {
    color: var(--text-muted, #666);
    min-width: 64px;
    font-size: 0.7rem;
  }

  /* Indicators */
  .pnd-indicators {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .pnd-indicator {
    font-size: 0.68rem;
    padding: 2px 8px;
    border-radius: 12px;
    background: var(--bg-tertiary, #1e1e1e);
    border: 1px solid var(--border-subtle, rgba(255,255,255,0.06));
    color: var(--text-muted, #666);
  }

  .pnd-indicator--on { color: var(--accent-success, #5fbf8b); border-color: rgba(95,191,139,0.3); }
  .pnd-indicator--neutral { color: var(--text-tertiary, #8a8a8a); }

  /* Section */
  .pnd-section { display: flex; flex-direction: column; gap: 6px; }

  .pnd-section-label {
    font-size: 0.68rem;
    font-weight: 600;
    color: var(--text-muted, #666);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin: 0;
  }

  .pnd-excerpt {
    margin: 0;
    font-size: 0.78rem;
    color: var(--text-secondary, #b4b4b4);
    line-height: 1.55;
    font-style: italic;
    padding: 8px 10px;
    background: var(--bg-secondary, #181818);
    border-left: 2px solid var(--glass-border, rgba(255,255,255,0.1));
    border-radius: 0 4px 4px 0;
  }

  /* Convergence */
  .pnd-convergence {
    padding: 10px 12px;
    background: rgba(249,115,22,0.08);
    border: 1px solid rgba(249,115,22,0.2);
    border-radius: 6px;
  }

  .pnd-convergence-badge {
    font-size: 0.65rem;
    font-weight: 700;
    letter-spacing: 0.06em;
  }

  .pnd-convergence-text {
    margin: 0;
    font-size: 0.78rem;
    color: var(--text-secondary, #b4b4b4);
  }

  /* Dead end */
  .pnd-dead-end {
    flex-direction: row;
    align-items: flex-start;
    gap: 8px;
    padding: 10px 12px;
    background: var(--alert-danger-bg, rgba(248,81,73,0.1));
    border: 1px solid rgba(220,38,38,0.3);
    border-radius: 6px;
    font-size: 0.78rem;
    color: var(--accent-danger, #e06d5f);
  }

  .pnd-dead-end p { margin: 0; }
  .pnd-dead-icon { flex-shrink: 0; }

  /* Actions */
  .pnd-actions {
    display: flex;
    gap: 8px;
    margin-top: auto;
    padding-top: 4px;
  }

  .pnd-btn {
    flex: 1;
    padding: 8px 12px;
    border-radius: 6px;
    font-size: 0.78rem;
    font-weight: 500;
    cursor: pointer;
    border: 1px solid transparent;
    transition: background 0.15s, border-color 0.15s;
  }

  .pnd-btn--primary {
    background: var(--bg-elevated, #1e1e1e);
    border-color: var(--glass-border, rgba(255,255,255,0.1));
    color: var(--text-primary, #ececec);
  }

  .pnd-btn--primary:hover {
    background: var(--bg-hover, #282828);
    border-color: var(--glass-border-hover, rgba(255,255,255,0.18));
  }

  .pnd-btn--secondary {
    background: transparent;
    border-color: var(--border-subtle, rgba(255,255,255,0.06));
    color: var(--text-tertiary, #8a8a8a);
  }

  .pnd-btn--secondary:hover {
    background: var(--bg-secondary, #181818);
    color: var(--text-secondary, #b4b4b4);
  }
</style>
