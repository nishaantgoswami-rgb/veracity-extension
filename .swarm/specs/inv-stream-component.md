# EvidenceStream.svelte — Stats bar + evidence ticker

## What to Build

Create `crates/desktop/ui/src/lib/components/investigation/EvidenceStream.svelte`

Compact stats bar with animated counters + scrolling evidence ticker.

## File

```svelte
<script lang="ts">
  interface EvidenceEntry {
    id: string;
    title: string;
    source_url: string;
    ts: number;
  }

  let {
    sourcesFound = 0,
    claimsExtracted = 0,
    confidence = 0,
    stability = 'shifting',
    recentEvidence = [] as EvidenceEntry[],
  }: {
    sourcesFound: number;
    claimsExtracted: number;
    confidence: number;
    stability: string;
    recentEvidence: EvidenceEntry[];
  } = $props();

  function hostname(url: string): string {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; }
  }

  // Show only last 5 evidence entries
  let visibleEvidence = $derived(recentEvidence.slice(-5).reverse());
</script>

<div class="es">
  <!-- Stats bar -->
  <div class="es-stats">
    <div class="es-stat">
      <span class="es-stat-value">{sourcesFound}</span>
      <span class="es-stat-label">sources</span>
    </div>
    <div class="es-stat">
      <span class="es-stat-value">{claimsExtracted}</span>
      <span class="es-stat-label">claims</span>
    </div>
    <div class="es-divider"></div>
    {#if confidence > 0}
      <div class="es-confidence">
        <div class="es-conf-bar">
          <div class="es-conf-fill" style="width: {confidence * 100}%"></div>
        </div>
        <span class="es-conf-label">{Math.round(confidence * 100)}%</span>
      </div>
      <div class="es-stability" class:es-stable={stability === 'stable'}
           class:es-stabilizing={stability === 'stabilizing'}>
        {stability}
      </div>
    {/if}
  </div>

  <!-- Evidence ticker -->
  {#if visibleEvidence.length > 0}
    <div class="es-ticker">
      {#each visibleEvidence as ev (ev.id)}
        <div class="es-tick-item">
          <span class="es-tick-domain">{hostname(ev.source_url)}</span>
          <span class="es-tick-title">{ev.title}</span>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .es {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* Stats bar */
  .es-stats {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 8px;
    background: rgba(255, 255, 255, 0.03);
    border-radius: 6px;
  }

  .es-stat {
    display: flex;
    align-items: baseline;
    gap: 4px;
  }

  .es-stat-value {
    font-size: 1.1rem;
    font-weight: 700;
    color: var(--text-primary, #e2e8f0);
    font-variant-numeric: tabular-nums;
    transition: all 0.3s ease;
  }

  .es-stat-label {
    font-size: 0.6rem;
    color: var(--text-muted, #64748b);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .es-divider {
    width: 1px;
    height: 20px;
    background: var(--glass-border, rgba(255,255,255,0.1));
  }

  .es-confidence {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1;
  }

  .es-conf-bar {
    flex: 1;
    height: 4px;
    background: rgba(255, 255, 255, 0.08);
    border-radius: 2px;
    overflow: hidden;
  }

  .es-conf-fill {
    height: 100%;
    background: #60a5fa;
    border-radius: 2px;
    transition: width 0.8s ease;
  }

  .es-conf-label {
    font-size: 0.7rem;
    font-weight: 600;
    color: #60a5fa;
    font-variant-numeric: tabular-nums;
    min-width: 28px;
  }

  .es-stability {
    font-size: 0.6rem;
    padding: 2px 6px;
    border-radius: 3px;
    background: rgba(251, 191, 36, 0.15);
    color: #fbbf24;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .es-stabilizing {
    background: rgba(96, 165, 250, 0.15);
    color: #60a5fa;
  }
  .es-stable {
    background: rgba(52, 211, 153, 0.15);
    color: #34d399;
  }

  /* Evidence ticker */
  .es-ticker {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 90px;
    overflow: hidden;
  }

  .es-tick-item {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
    animation: tick-slide 0.3s ease-out;
  }

  @keyframes tick-slide {
    from { opacity: 0; transform: translateX(20px); }
    to { opacity: 1; transform: translateX(0); }
  }

  .es-tick-domain {
    font-size: 0.6rem;
    font-weight: 600;
    color: #60a5fa;
    background: rgba(96, 165, 250, 0.1);
    padding: 1px 5px;
    border-radius: 3px;
    flex-shrink: 0;
    max-width: 100px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .es-tick-title {
    font-size: 0.7rem;
    color: var(--text-secondary, #94a3b8);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
```

## Notes

- Pure presentational — receives data via props
- Stats bar: source count, claim count, confidence bar with %, stability badge
- Ticker shows last 5 evidence items with slide-in animation
- Domain extracted from URL for compact display
- Stability badge color: yellow (shifting), blue (stabilizing), green (stable)
