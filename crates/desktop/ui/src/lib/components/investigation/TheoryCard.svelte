<script lang="ts">
  // ── Types ────────────────────────────────────────────────────
  export interface EvidenceBalance {
    supporting_count: number;
    contradicting_count: number;
    qualifying_count: number;
    total_strength: number;
    contra_strength: number;
    net_support: number;
    balance_ratio: number;
  }

  export interface TheoryEvidenceLink {
    claim_id: string;
    relationship: string;
    strength: number;
  }

  export interface WorkingTheory {
    id: string;
    statement: string;
    summary: string;
    reasoning_chain: string;
    evidence_links: TheoryEvidenceLink[];
    evidence_balance: EvidenceBalance;
    status: string;
    created_by: string;
    user_id: string;
    last_updated: string;
  }

  interface Props {
    theory: WorkingTheory;
    onCompare?: (theoryId: string) => void;
    onDismiss?: (theoryId: string) => void;
    onSelect?: (theory: WorkingTheory) => void;
    compareActive?: boolean;
  }

  // ── Props ────────────────────────────────────────────────────
  let {
    theory,
    onCompare,
    onDismiss,
    onSelect,
    compareActive = false,
  }: Props = $props();

  // ── Derived ──────────────────────────────────────────────────
  let balancePct = $derived(
    Math.round(Math.max(0, Math.min(100, theory.evidence_balance.balance_ratio * 100))
  ));

  let contraPct = $derived(100 - balancePct);

  let statusColor = $derived(
    theory.status === 'dismissed' || theory.status === 'abandoned'
      ? 'var(--text-muted)'
      : 'var(--provenance-high)'
  );

  let isAI = $derived(theory.created_by === 'ai' || theory.created_by === 'system');

  function truncate(s: string, max: number): string {
    return s.length > max ? s.slice(0, max - 1) + '…' : s;
  }

  function formatRelTime(iso: string): string {
    try {
      const diff = Date.now() - new Date(iso).getTime();
      const mins = Math.floor(diff / 60000);
      if (mins < 60) return `${mins}m ago`;
      const hrs = Math.floor(mins / 60);
      if (hrs < 24) return `${hrs}h ago`;
      return `${Math.floor(hrs / 24)}d ago`;
    } catch { return iso; }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="tc"
  class:tc--dismissed={theory.status === 'dismissed' || theory.status === 'abandoned'}
  onclick={() => onSelect?.(theory)}
  role="button"
  tabindex="0"
  onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') onSelect?.(theory); }}
  aria-label="Theory: {theory.statement}"
>
  <!-- Header row: status dot + creator badge -->
  <div class="tc-header">
    <span class="tc-status-dot" style="background: {statusColor}" title={theory.status}></span>
    <span class="tc-time">{formatRelTime(theory.last_updated)}</span>
    <span class="tc-creator-badge" class:tc-creator-badge--ai={isAI}>
      {isAI ? 'AI' : 'You'}
    </span>
  </div>

  <!-- Statement -->
  <p class="tc-statement">{truncate(theory.statement, 120)}</p>

  <!-- Evidence balance bar (THE key visual) -->
  <div class="tc-bar-section">
    <div class="tc-bar" role="meter" aria-valuenow={balancePct} aria-valuemin={0} aria-valuemax={100} aria-label="Evidence support {balancePct}%">
      {#if balancePct > 0}
        <div class="tc-bar-support" style="width: {balancePct}%"></div>
      {/if}
      {#if contraPct > 0}
        <div class="tc-bar-contra" style="width: {contraPct}%"></div>
      {/if}
    </div>
    <div class="tc-bar-labels">
      <span class="tc-bar-pct tc-bar-pct--support">{balancePct}% support</span>
      {#if theory.evidence_balance.contradicting_count > 0}
        <span class="tc-bar-pct tc-bar-pct--contra">{theory.evidence_balance.contradicting_count} contra</span>
      {/if}
    </div>
  </div>

  <!-- Counts row -->
  <div class="tc-counts">
    <span class="tc-count">
      <span class="tc-count-num">{theory.evidence_links.length}</span>
      <span class="tc-count-label">claims</span>
    </span>
    {#if theory.evidence_balance.contradicting_count > 0}
      <span class="tc-count tc-count--contra">
        <span class="tc-count-num">{theory.evidence_balance.contradicting_count}</span>
        <span class="tc-count-label">contradict</span>
      </span>
    {/if}
    {#if theory.evidence_balance.qualifying_count > 0}
      <span class="tc-count tc-count--qualify">
        <span class="tc-count-num">{theory.evidence_balance.qualifying_count}</span>
        <span class="tc-count-label">qualify</span>
      </span>
    {/if}
  </div>

  <!-- Actions -->
  <div class="tc-actions">
    {#if onCompare}
      <button
        class="tc-btn tc-btn--compare"
        class:tc-btn--compare-active={compareActive}
        onclick={(e) => { e.stopPropagation(); onCompare?.(theory.id); }}
        title="Compare this theory"
      >
        Compare
      </button>
    {/if}
    {#if onDismiss && theory.status !== 'dismissed'}
      <button
        class="tc-btn tc-btn--dismiss"
        onclick={(e) => { e.stopPropagation(); onDismiss?.(theory.id); }}
        title="Dismiss theory"
      >
        Dismiss
      </button>
    {/if}
  </div>
</div>

<style>
  .tc {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 240px;
    flex-shrink: 0;
    padding: 14px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-lg, 12px);
    cursor: pointer;
    transition: border-color var(--transition-fast, 0.15s ease), background var(--transition-fast, 0.15s ease);
    user-select: none;
  }

  .tc:hover {
    border-color: var(--glass-border-hover);
    background: var(--bg-hover);
  }

  .tc:focus-visible {
    outline: 2px solid var(--accent-primary);
    outline-offset: 2px;
  }

  .tc--dismissed {
    opacity: 0.5;
  }

  /* ── Header ── */
  .tc-header {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .tc-status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
    transition: background var(--transition-fast, 0.15s ease);
  }

  .tc-time {
    flex: 1;
    font-size: 0.68rem;
    color: var(--text-muted);
  }

  .tc-creator-badge {
    font-size: 0.6rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    border-radius: 3px;
    background: var(--glass-border);
    color: var(--text-tertiary);
    flex-shrink: 0;
  }

  .tc-creator-badge--ai {
    background: color-mix(in srgb, var(--accent-primary) 14%, transparent);
    color: var(--accent-primary);
  }

  /* ── Statement ── */
  .tc-statement {
    font-size: 0.82rem;
    font-weight: 500;
    color: var(--text-primary);
    line-height: 1.4;
    margin: 0;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
  }

  /* ── Balance bar ── */
  .tc-bar-section {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .tc-bar {
    display: flex;
    height: 8px;
    border-radius: 4px;
    overflow: hidden;
    background: var(--bg-tertiary, #1e1e1e);
  }

  .tc-bar-support {
    background: var(--provenance-high, #3fb950);
    transition: width 0.4s ease;
  }

  .tc-bar-contra {
    background: var(--provenance-low, #f85149);
    transition: width 0.4s ease;
  }

  .tc-bar-labels {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .tc-bar-pct {
    font-size: 0.68rem;
    font-weight: 600;
  }

  .tc-bar-pct--support {
    color: var(--provenance-high, #3fb950);
  }

  .tc-bar-pct--contra {
    color: var(--provenance-low, #f85149);
  }

  /* ── Counts ── */
  .tc-counts {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .tc-count {
    display: inline-flex;
    align-items: baseline;
    gap: 3px;
    font-size: 0.7rem;
    color: var(--text-secondary);
  }

  .tc-count--contra .tc-count-num {
    color: var(--provenance-low, #f85149);
  }

  .tc-count--qualify .tc-count-num {
    color: var(--accent-warning, #e3b15b);
  }

  .tc-count-num {
    font-weight: 700;
    font-size: 0.78rem;
    color: var(--text-primary);
  }

  .tc-count-label {
    color: var(--text-muted);
  }

  /* ── Actions ── */
  .tc-actions {
    display: flex;
    gap: 6px;
    margin-top: 2px;
  }

  .tc-btn {
    flex: 1;
    padding: 5px 8px;
    border-radius: var(--border-radius-sm, 4px);
    font-size: 0.7rem;
    font-weight: 600;
    font-family: var(--font-sans);
    cursor: pointer;
    border: 1px solid transparent;
    transition: all var(--transition-fast, 0.15s ease);
    text-align: center;
  }

  .tc-btn--compare {
    background: var(--bg-tertiary, #1e1e1e);
    border-color: var(--glass-border);
    color: var(--text-secondary);
  }

  .tc-btn--compare:hover {
    border-color: var(--glass-border-hover);
    color: var(--text-primary);
  }

  .tc-btn--compare-active {
    background: color-mix(in srgb, var(--accent-primary) 18%, transparent);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .tc-btn--dismiss {
    background: transparent;
    border-color: var(--glass-border);
    color: var(--text-muted);
  }

  .tc-btn--dismiss:hover {
    border-color: var(--accent-danger);
    color: var(--accent-danger);
  }
</style>
