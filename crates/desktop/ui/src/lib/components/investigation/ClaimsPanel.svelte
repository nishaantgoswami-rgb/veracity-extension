<script lang="ts">
  import type { InvestigationClaim, ClaimStatus } from '../../types/investigation';

  let { claims, onTraceProvenance }: {
    claims: InvestigationClaim[];
    onTraceProvenance?: (claimText: string, sourceUrls: string[]) => void;
  } = $props();

  // Filter state
  let activeFilter: ClaimStatus | 'all' = $state('all');

  // Expanded claim tracking
  let expandedClaims: Set<number> = $state(new Set());

  // Counts per status
  let counts = $derived({
    all: claims.length,
    verified: claims.filter(c => c.status === 'verified').length,
    disputed: claims.filter(c => c.status === 'disputed').length,
    unverified: claims.filter(c => c.status === 'unverified').length,
    opinion: claims.filter(c => c.status === 'opinion').length,
  });

  // Filtered claims
  let filteredClaims = $derived(
    activeFilter === 'all'
      ? claims
      : claims.filter(c => c.status === activeFilter)
  );

  function toggleExpand(index: number) {
    const next = new Set(expandedClaims);
    if (next.has(index)) {
      next.delete(index);
    } else {
      next.add(index);
    }
    expandedClaims = next;
  }

  function isExpanded(index: number): boolean {
    return expandedClaims.has(index);
  }

  const filters: Array<{ key: ClaimStatus | 'all'; label: string }> = [
    { key: 'all', label: 'All' },
    { key: 'verified', label: 'Verified' },
    { key: 'disputed', label: 'Disputed' },
    { key: 'unverified', label: 'Unverified' },
    { key: 'opinion', label: 'Opinion' },
  ];
</script>

<div class="cp">
  {#if claims.length === 0}
    <div class="cp-empty">
      <p class="cp-empty-text">No claims extracted from this investigation.</p>
    </div>
  {:else}
    <!-- Filter bar -->
    <div class="cp-filters">
      {#each filters as filter}
        <button
          class="cp-filter-pill"
          class:active={activeFilter === filter.key}
          class:verified={filter.key === 'verified'}
          class:disputed={filter.key === 'disputed'}
          class:unverified={filter.key === 'unverified'}
          class:opinion={filter.key === 'opinion'}
          onclick={() => activeFilter = filter.key}
        >
          {filter.label}
          <span class="cp-filter-count">{counts[filter.key]}</span>
        </button>
      {/each}
    </div>

    <!-- Claim cards -->
    <div class="cp-list">
      {#each filteredClaims as claim}
        {@const globalIndex = claims.indexOf(claim)}
        {@const expanded = isExpanded(globalIndex)}
        <div
          class="cp-card"
          class:verified={claim.status === 'verified'}
          class:disputed={claim.status === 'disputed'}
          class:unverified={claim.status === 'unverified'}
          class:opinion={claim.status === 'opinion'}
        >
          <div class="cp-card-header">
            <div class="cp-card-left">
              <span class="cp-status-badge">{claim.status}</span>
              <span class="cp-confidence-label">{Math.round(claim.confidence * 100)}%</span>
            </div>
            <div class="cp-card-actions">
              {#if onTraceProvenance}
                {@const sourceUrls = claim.evidence_chain.map(e => e.source_url).filter(Boolean)}
                <button
                  class="cp-trace-btn"
                  onclick={() => onTraceProvenance?.(claim.text, sourceUrls)}
                  title="Trace provenance for this claim"
                  aria-label="Trace provenance"
                >
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                    <circle cx="12" cy="12" r="3"/>
                    <path d="M12 2v3M12 19v3M2 12h3M19 12h3"/>
                    <path d="M4.93 4.93l2.12 2.12M16.95 16.95l2.12 2.12M4.93 19.07l2.12-2.12M16.95 7.05l2.12-2.12"/>
                  </svg>
                  Trace
                </button>
              {/if}
              {#if claim.evidence_chain.length > 0}
                <button
                  class="cp-expand-btn"
                  class:open={expanded}
                  onclick={() => toggleExpand(globalIndex)}
                  aria-label={expanded ? 'Collapse evidence' : 'Expand evidence'}
                >
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round">
                    <polyline points="6 9 12 15 18 9"/>
                  </svg>
                </button>
              {/if}
            </div>
          </div>

          <p class="cp-claim-text">{claim.text}</p>

          <!-- Confidence bar -->
          <div class="cp-confidence-bar">
            <div
              class="cp-confidence-fill"
              style="width: {Math.round(claim.confidence * 100)}%"
            ></div>
          </div>

          {#if claim.reasoning}
            <p class="cp-reasoning">{claim.reasoning}</p>
          {/if}

          <!-- Expanded evidence chain -->
          {#if expanded && claim.evidence_chain.length > 0}
            <div class="cp-evidence-chain">
              <span class="cp-evidence-heading">Evidence Chain</span>
              {#each claim.evidence_chain as link}
                <div
                  class="cp-evidence-item"
                  class:supports={link.relationship === 'supports'}
                  class:contradicts={link.relationship === 'contradicts'}
                  class:qualifies={link.relationship === 'qualifies'}
                >
                  <div class="cp-evidence-top">
                    <span class="cp-evidence-rel-badge">{link.relationship}</span>
                    <a
                      href={link.source_url}
                      target="_blank"
                      rel="noopener"
                      class="cp-evidence-source-title"
                    >
                      {link.source_title}
                    </a>
                  </div>
                  {#if link.excerpt}
                    <blockquote class="cp-evidence-excerpt">{link.excerpt}</blockquote>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .cp {
    max-width: 100%;
  }

  .cp-empty {
    padding: 32px;
    text-align: center;
  }

  .cp-empty-text {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }

  /* ── Filter bar ── */
  .cp-filters {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    margin-bottom: 20px;
  }

  .cp-filter-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 20px;
    background: transparent;
    color: var(--text-tertiary);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.15s;
  }

  .cp-filter-pill:hover {
    border-color: var(--glass-border-hover);
    color: var(--text-secondary);
  }

  .cp-filter-pill.active {
    background: var(--glass-border-glow);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .cp-filter-pill.active.verified {
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
    border-color: var(--accent-success);
    color: var(--accent-success);
  }

  .cp-filter-pill.active.disputed {
    background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
    border-color: var(--accent-danger);
    color: var(--accent-danger);
  }

  .cp-filter-pill.active.unverified {
    background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
    border-color: var(--accent-warning);
    color: var(--accent-warning);
  }

  .cp-filter-pill.active.opinion {
    background: color-mix(in srgb, var(--text-muted) 12%, transparent);
    border-color: var(--text-muted);
    color: var(--text-muted);
  }

  .cp-filter-count {
    font-size: 0.65rem;
    font-weight: 700;
    min-width: 18px;
    height: 18px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 9px;
    background: var(--glass-border);
  }

  .cp-filter-pill.active .cp-filter-count {
    background: var(--glass-border-glow);
  }

  /* ── Claim cards ── */
  .cp-list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(380px, 1fr));
    gap: 10px;
  }

  .cp-card {
    padding: 12px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-secondary);
    transition: border-color 0.15s;
  }

  .cp-card:hover {
    border-color: var(--glass-border-hover);
  }

  .cp-card.verified {
    border-left: 3px solid var(--accent-success);
  }

  .cp-card.disputed {
    border-left: 3px solid var(--accent-danger);
  }

  .cp-card.unverified {
    border-left: 3px solid var(--accent-warning);
  }

  .cp-card.opinion {
    border-left: 3px solid var(--text-muted);
  }

  .cp-card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }

  .cp-card-left {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .cp-status-badge {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 3px 8px;
    border-radius: 4px;
  }

  .cp-card.verified .cp-status-badge {
    background: color-mix(in srgb, var(--accent-success) 15%, transparent);
    color: var(--accent-success);
  }

  .cp-card.disputed .cp-status-badge {
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
    color: var(--accent-danger);
  }

  .cp-card.unverified .cp-status-badge {
    background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
    color: var(--accent-warning);
  }

  .cp-card.opinion .cp-status-badge {
    background: color-mix(in srgb, var(--text-muted) 15%, transparent);
    color: var(--text-muted);
  }

  .cp-confidence-label {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .cp-card-actions {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .cp-trace-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    height: 26px;
    border: 1px solid var(--glass-border);
    border-radius: 5px;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.68rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.15s;
    white-space: nowrap;
  }

  .cp-trace-btn:hover {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 8%, transparent);
  }

  .cp-expand-btn {
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
  }

  .cp-expand-btn:hover {
    background: var(--bg-hover);
    color: var(--text-secondary);
  }

  .cp-expand-btn.open {
    transform: rotate(180deg);
  }

  .cp-claim-text {
    font-size: 0.9rem;
    color: var(--text-primary);
    line-height: 1.6;
    margin: 0 0 10px;
  }

  /* ── Confidence bar ── */
  .cp-confidence-bar {
    height: 3px;
    background: var(--bg-tertiary);
    border-radius: 2px;
    overflow: hidden;
    margin-bottom: 8px;
  }

  .cp-confidence-fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.3s ease;
  }

  .cp-card.verified .cp-confidence-fill {
    background: var(--accent-success);
  }

  .cp-card.disputed .cp-confidence-fill {
    background: var(--accent-danger);
  }

  .cp-card.unverified .cp-confidence-fill {
    background: var(--accent-warning);
  }

  .cp-card.opinion .cp-confidence-fill {
    background: var(--text-muted);
  }

  .cp-reasoning {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    line-height: 1.5;
    margin: 0 0 4px;
    font-style: italic;
  }

  /* ── Evidence chain (expanded) ── */
  .cp-evidence-chain {
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--glass-border);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .cp-evidence-heading {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .cp-evidence-item {
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--bg-tertiary);
  }

  .cp-evidence-item.supports {
    border-left: 3px solid var(--accent-success);
  }

  .cp-evidence-item.contradicts {
    border-left: 3px solid var(--accent-danger);
  }

  .cp-evidence-item.qualifies {
    border-left: 3px solid var(--accent-warning);
  }

  .cp-evidence-top {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }

  .cp-evidence-rel-badge {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 3px;
  }

  .cp-evidence-item.supports .cp-evidence-rel-badge {
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
    color: var(--accent-success);
  }

  .cp-evidence-item.contradicts .cp-evidence-rel-badge {
    background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
    color: var(--accent-danger);
  }

  .cp-evidence-item.qualifies .cp-evidence-rel-badge {
    background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
    color: var(--accent-warning);
  }

  .cp-evidence-source-title {
    font-size: 0.8rem;
    color: var(--accent-primary);
    text-decoration: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cp-evidence-source-title:hover {
    text-decoration: underline;
  }

  .cp-evidence-excerpt {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    line-height: 1.5;
    margin: 0;
    padding-left: 10px;
    border-left: 2px solid var(--glass-border);
    font-style: italic;
  }

  /* ── Responsive ── */
  @media (max-width: 768px) {
    .cp-filters {
      gap: 4px;
    }

    .cp-filter-pill {
      padding: 5px 10px;
      font-size: 0.7rem;
    }

    .cp-card {
      padding: 12px;
    }
  }
</style>
