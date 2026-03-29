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
    try { return new URL(url).hostname.replace(/^www\\./, ''); } catch { return ''; }
  }

  let visibleEvidence = $derived(recentEvidence.slice(-5).reverse());
</script>

<div class="es">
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
      <div class="es-stability" class:es-stable={stability === 'stable'} class:es-stabilizing={stability === 'stabilizing'}>
        {stability}
      </div>
    {/if}
  </div>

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
  .es { display: flex; flex-direction: column; gap: 6px; }
  .es-stats { display: flex; align-items: center; gap: 12px; padding: 6px 8px; background: var(--glass-border-light); border-radius: 6px; }
  .es-stat { display: flex; align-items: baseline; gap: 4px; }
  .es-stat-value { font-size: 1.1rem; font-weight: 700; color: var(--text-primary); font-variant-numeric: tabular-nums; transition: all 0.3s ease; }
  .es-stat-label { font-size: 0.6rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.05em; }
  .es-divider { width: 1px; height: 20px; background: var(--glass-border); }
  .es-confidence { display: flex; align-items: center; gap: 6px; flex: 1; }
  .es-conf-bar { flex: 1; height: 4px; background: var(--glass-border); border-radius: 2px; overflow: hidden; }
  .es-conf-fill { height: 100%; background: var(--source-government); border-radius: 2px; transition: width 0.8s ease; }
  .es-conf-label { font-size: 0.7rem; font-weight: 600; color: var(--source-government); font-variant-numeric: tabular-nums; min-width: 28px; }
  .es-stability { font-size: 0.6rem; padding: 2px 6px; border-radius: 3px; background: color-mix(in srgb, var(--accent-warning) 15%, transparent); color: var(--accent-warning); text-transform: uppercase; letter-spacing: 0.04em; }
  .es-stabilizing { background: color-mix(in srgb, var(--source-government) 15%, transparent); color: var(--source-government); }
  .es-stable { background: color-mix(in srgb, var(--accent-success) 15%, transparent); color: var(--accent-success); }
  .es-ticker { display: flex; flex-direction: column; gap: 2px; max-height: 90px; overflow: hidden; }
  .es-tick-item { display: flex; align-items: center; gap: 6px; padding: 3px 8px; animation: tick-slide 0.3s ease-out; }
  @keyframes tick-slide { from { opacity: 0; transform: translateX(20px); } to { opacity: 1; transform: translateX(0); } }
  .es-tick-domain { font-size: 0.6rem; font-weight: 600; color: var(--source-government); background: color-mix(in srgb, var(--source-government) 10%, transparent); padding: 1px 5px; border-radius: 3px; flex-shrink: 0; max-width: 100px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .es-tick-title { font-size: 0.7rem; color: var(--text-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
