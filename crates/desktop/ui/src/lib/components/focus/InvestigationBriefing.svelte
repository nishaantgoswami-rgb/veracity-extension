<script lang="ts">
  import type { KgNode, KgEdge } from '../../types/focus';

  let {
    nodes,
    edges,
    onSelectNode,
  }: {
    nodes: KgNode[];
    edges: KgEdge[];
    onSelectNode?: (id: string) => void;
  } = $props();

  /** Strip markdown bold markers and truncation from label text. */
  function cleanLabel(label: string): string {
    return label.replace(/\*\*/g, '').replace(/\s*\.\.\.$/, '');
  }

  /** Get hostname from a URL stored in display_name or label. */
  function extractDomain(text: string): string {
    try {
      const url = text.startsWith('http') ? text : '';
      if (!url) return '';
      return new URL(url).hostname.replace(/^www\./, '');
    } catch {
      return '';
    }
  }

  // ── Separate claims from sources ──
  let claims = $derived(nodes.filter(n => n.node_type === 'claim'));
  let sources = $derived(nodes.filter(n => n.node_type === 'source'));
  let entities = $derived(nodes.filter(n => n.node_type === 'entity' || n.node_type === 'event' || n.node_type === 'concept'));

  // ── Build claim→source lookup via edges ──
  let claimSources = $derived.by(() => {
    const sourceSet = new Set(sources.map(s => s.id));
    const map = new Map<string, KgNode[]>();
    for (const edge of edges) {
      // edges go claim→source or source→claim
      let claimId: string | null = null;
      let sourceId: string | null = null;
      if (sourceSet.has(edge.to_node_id) && !sourceSet.has(edge.from_node_id)) {
        claimId = edge.from_node_id;
        sourceId = edge.to_node_id;
      } else if (sourceSet.has(edge.from_node_id) && !sourceSet.has(edge.to_node_id)) {
        claimId = edge.to_node_id;
        sourceId = edge.from_node_id;
      }
      if (claimId && sourceId) {
        const src = sources.find(s => s.id === sourceId);
        if (src) {
          if (!map.has(claimId)) map.set(claimId, []);
          const existing = map.get(claimId)!;
          // Deduplicate by source ID
          if (!existing.some(s => s.id === src.id)) {
            existing.push(src);
          }
        }
      }
    }
    return map;
  });

  // ── Theme classification ──
  interface Theme {
    id: string;
    label: string;
    icon: string;
    claims: KgNode[];
  }

  const THEME_RULES: { id: string; label: string; icon: string; keywords: RegExp }[] = [
    { id: 'military', label: 'Military Operations', icon: '⚔', keywords: /military|attack|strike|killed|rescue|fighter|airman|combat|bomb|missile|shoot|weapon|drone/i },
    { id: 'diplomacy', label: 'Diplomacy & Negotiations', icon: '🤝', keywords: /negotiat|ceasefire|talk|diplom|mediator|peace|agreement|deal|pause|truce/i },
    { id: 'economic', label: 'Economic Impact', icon: '📉', keywords: /oil|energy|supply|economic|price|food|fertilizer|agriculture|aluminum|fuel|trade|shipping|market|crude|barrel|cost|commodity/i },
    { id: 'strategic', label: 'Strategic & Geopolitical', icon: '🌍', keywords: /strait|hormuz|blockade|sanction|nuclear|geopolit|alliance|coalition|region|territory/i },
  ];

  // ── Gap detection: claims about unknowns (computed first so themes can exclude them) ──
  let gapIds = $derived.by(() => {
    const ids = new Set<string>();
    for (const c of claims) {
      const label = c.label.toLowerCase();
      if (
        label.includes('not specified') ||
        label.includes('no information') ||
        label.includes('remain') ||
        label.includes('undisclosed') ||
        label.includes('unclear') ||
        label.includes('unknown') ||
        label.includes('unconfirmed') ||
        label.includes('not been')
      ) {
        ids.add(c.id);
      }
    }
    return ids;
  });

  let gaps = $derived(claims.filter(c => gapIds.has(c.id)));

  // ── Theme classification (excludes gaps) ──
  let themes = $derived.by(() => {
    const result: Theme[] = [];
    const assigned = new Set<string>();

    for (const rule of THEME_RULES) {
      const themeClaims: KgNode[] = [];
      for (const claim of claims) {
        if (assigned.has(claim.id)) continue;
        if (gapIds.has(claim.id)) continue; // gaps get their own section
        if (rule.keywords.test(claim.label)) {
          themeClaims.push(claim);
          assigned.add(claim.id);
        }
      }
      if (themeClaims.length > 0) {
        result.push({ id: rule.id, label: rule.label, icon: rule.icon, claims: themeClaims });
      }
    }

    // Unassigned non-gap claims go into "Other Findings"
    const unassigned = claims.filter(c => !assigned.has(c.id) && !gapIds.has(c.id));
    if (unassigned.length > 0) {
      result.push({ id: 'other', label: 'Other Findings', icon: '📋', claims: unassigned });
    }

    return result;
  });

  // Stats
  let sourceCount = $derived(sources.length);
  let claimCount = $derived(claims.length);
  let gapCount = $derived(gaps.length);
</script>

<div class="ib">
  <!-- Stats bar -->
  <div class="ib-stats">
    <div class="ib-stat">
      <span class="ib-stat-value">{claimCount}</span>
      <span class="ib-stat-label">findings</span>
    </div>
    <div class="ib-stat">
      <span class="ib-stat-value">{sourceCount}</span>
      <span class="ib-stat-label">sources</span>
    </div>
    {#if entities.length > 0}
      <div class="ib-stat">
        <span class="ib-stat-value">{entities.length}</span>
        <span class="ib-stat-label">entities</span>
      </div>
    {/if}
    {#if gapCount > 0}
      <div class="ib-stat ib-stat--gaps">
        <span class="ib-stat-value">{gapCount}</span>
        <span class="ib-stat-label">gaps</span>
      </div>
    {/if}
  </div>

  <!-- Themes -->
  <div class="ib-themes">
    {#each themes as theme (theme.id)}
      <section class="ib-theme">
        <h3 class="ib-theme-header">
          <span class="ib-theme-icon">{theme.icon}</span>
          {theme.label}
          <span class="ib-theme-count">{theme.claims.length}</span>
        </h3>
        <ul class="ib-claims">
          {#each theme.claims as claim (claim.id)}
            <li class="ib-claim" class:ib-claim--gap={gaps.includes(claim)}>
              <button class="ib-claim-text" onclick={() => onSelectNode?.(claim.id)}>
                {cleanLabel(claim.label)}
              </button>
              {#if claimSources.has(claim.id)}
                <span class="ib-claim-sources">
                  {#each claimSources.get(claim.id)! as src}
                    <a
                      href={src.display_name?.startsWith('http') ? src.display_name : '#'}
                      target="_blank"
                      rel="noopener noreferrer"
                      class="ib-source-chip"
                      title={cleanLabel(src.label)}
                    >{cleanLabel(src.display_name || src.label).slice(0, 30)}</a>
                  {/each}
                </span>
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>

  <!-- Gaps section -->
  {#if gaps.length > 0}
    <section class="ib-gaps">
      <h3 class="ib-theme-header">
        <span class="ib-theme-icon">🔍</span>
        Intelligence Gaps
        <span class="ib-theme-count ib-theme-count--gap">{gaps.length}</span>
      </h3>
      <ul class="ib-claims">
        {#each gaps as gap (gap.id)}
          <li class="ib-claim ib-claim--gap">
            <button class="ib-claim-text" onclick={() => onSelectNode?.(gap.id)}>
              {cleanLabel(gap.label)}
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}

  <!-- Source reference -->
  {#if sources.length > 0}
    <section class="ib-source-ref">
      <h3 class="ib-theme-header">
        <span class="ib-theme-icon">📄</span>
        Sources
      </h3>
      <div class="ib-source-list">
        {#each sources as src, i (src.id)}
          <a
            href={src.display_name?.startsWith('http') ? src.display_name : '#'}
            target="_blank"
            rel="noopener noreferrer"
            class="ib-source-pill"
            title={cleanLabel(src.label)}
          >
            <span class="ib-pill-num">{i + 1}</span>
            <span class="ib-pill-label">{cleanLabel(src.label).slice(0, 60)}</span>
          </a>
        {/each}
      </div>
    </section>
  {/if}

  {#if claims.length === 0 && sources.length === 0}
    <div class="ib-empty">
      <p class="ib-empty-title">No findings yet</p>
      <p class="ib-empty-sub">Start an inquiry or resume the engine to begin building the knowledge base.</p>
    </div>
  {/if}
</div>

<style>
  .ib {
    padding: 24px 32px;
    max-width: 800px;
    overflow-y: auto;
    height: 100%;
  }

  /* ── Stats ── */
  .ib-stats {
    display: flex;
    gap: 20px;
    margin-bottom: 28px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--glass-border-light);
  }

  .ib-stat {
    display: flex;
    align-items: baseline;
    gap: 5px;
  }

  .ib-stat-value {
    font-size: 1.4rem;
    font-weight: 700;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .ib-stat-label {
    font-size: 0.7rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .ib-stat--gaps .ib-stat-value {
    color: var(--accent-warning, #e6a020);
  }

  /* ── Themes ── */
  .ib-themes {
    display: flex;
    flex-direction: column;
    gap: 24px;
  }

  .ib-theme-header {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.75rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    margin: 0 0 10px;
    padding: 0;
    border: none;
  }

  .ib-theme-icon {
    font-size: 0.85rem;
  }

  .ib-theme-count {
    font-size: 0.6rem;
    font-weight: 600;
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 12%, transparent);
    border-radius: 10px;
    padding: 1px 7px;
    margin-left: auto;
  }

  .ib-theme-count--gap {
    color: var(--accent-warning, #e6a020);
    background: color-mix(in srgb, var(--accent-warning, #e6a020) 12%, transparent);
  }

  /* ── Claims ── */
  .ib-claims {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .ib-claim {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
    padding: 8px 12px;
    border-radius: 8px;
    border-left: 3px solid var(--glass-border);
    background: var(--bg-tertiary);
    transition: border-color 0.15s;
  }

  .ib-claim:hover {
    border-left-color: var(--accent-primary);
  }

  .ib-claim--gap {
    border-left-color: var(--accent-warning, #e6a020);
    background: color-mix(in srgb, var(--accent-warning, #e6a020) 4%, var(--bg-tertiary));
  }

  .ib-claim-text {
    background: none;
    border: none;
    padding: 0;
    font: inherit;
    font-size: 0.82rem;
    color: var(--text-secondary);
    line-height: 1.5;
    cursor: pointer;
    text-align: left;
    flex: 1 1 100%;
  }

  .ib-claim-text:hover {
    color: var(--text-primary);
  }

  .ib-claim-sources {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 2px;
  }

  .ib-source-chip {
    font-size: 0.6rem;
    color: var(--text-muted);
    background: var(--bg-secondary);
    padding: 1px 7px;
    border-radius: 10px;
    text-decoration: none;
    border: 1px solid var(--glass-border);
    transition: color 0.12s, border-color 0.12s;
    white-space: nowrap;
  }

  .ib-source-chip:hover {
    color: var(--text-primary);
    border-color: var(--accent-primary);
  }

  /* ── Gaps ── */
  .ib-gaps {
    margin-top: 24px;
    padding-top: 24px;
    border-top: 1px solid var(--glass-border-light);
  }

  /* ── Source reference ── */
  .ib-source-ref {
    margin-top: 24px;
    padding-top: 24px;
    border-top: 1px solid var(--glass-border-light);
  }

  .ib-source-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .ib-source-pill {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 6px;
    text-decoration: none;
    color: var(--text-secondary);
    font-size: 0.78rem;
    transition: background 0.12s;
  }

  .ib-source-pill:hover {
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .ib-pill-num {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 18px;
    height: 18px;
    font-size: 0.6rem;
    font-weight: 700;
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 12%, transparent);
    border-radius: 9px;
    padding: 0 4px;
    flex-shrink: 0;
  }

  .ib-pill-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* ── Empty state ── */
  .ib-empty {
    text-align: center;
    padding: 60px 20px;
  }

  .ib-empty-title {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 6px;
  }

  .ib-empty-sub {
    font-size: 0.8rem;
    color: var(--text-muted);
    margin: 0;
  }
</style>
