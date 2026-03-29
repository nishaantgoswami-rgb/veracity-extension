<script lang="ts">
  import type { NarrativeFrame } from '../../types/investigation';

  let { narratives }: { narratives: NarrativeFrame[] } = $props();

  // Accent color palette for narrative frames — cycles through
  const FRAME_ACCENTS = [
    'var(--source-government)', // blue
    'var(--source-independent)', // warm
    'var(--accent-warning)', // amber
    'var(--accent-success)', // emerald
    'var(--accent-danger)', // coral
    'var(--source-msm)', // muted blue
    'var(--provenance-medium)', // gold
    'var(--source-substack)', // orange
  ];

  function accentFor(index: number): string {
    return FRAME_ACCENTS[index % FRAME_ACCENTS.length];
  }
</script>

<div class="nm">
  {#if narratives.length === 0}
    <div class="nm-empty">
      <p class="nm-empty-text">No narrative frames detected in this investigation.</p>
    </div>
  {:else}
    <div class="nm-grid">
      {#each narratives as narrative, i}
        {@const accent = accentFor(i)}
        <div class="nm-card" style="--frame-accent: {accent}">
          <div class="nm-card-accent"></div>

          <div class="nm-card-body">
            <h3 class="nm-label">{narrative.label}</h3>

            {#if narrative.emphasis.length > 0}
              <div class="nm-section">
                <span class="nm-section-label">Emphasis</span>
                <ul class="nm-points">
                  {#each narrative.emphasis as point}
                    <li>{point}</li>
                  {/each}
                </ul>
              </div>
            {/if}

            {#if narrative.omissions.length > 0}
              <div class="nm-section">
                <span class="nm-section-label">Omissions</span>
                <ul class="nm-points nm-omissions">
                  {#each narrative.omissions as point}
                    <li>{point}</li>
                  {/each}
                </ul>
              </div>
            {/if}

            {#if narrative.language_patterns && narrative.language_patterns.length > 0}
              <div class="nm-section">
                <span class="nm-section-label">Language Patterns</span>
                <div class="nm-tags">
                  {#each narrative.language_patterns as pattern}
                    <span class="nm-tag">{pattern}</span>
                  {/each}
                </div>
              </div>
            {/if}

            <div class="nm-footer">
              <span class="nm-source-count">
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
                  <path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/>
                  <polyline points="14 2 14 8 20 8"/>
                </svg>
                {narrative.source_urls.length} source{narrative.source_urls.length !== 1 ? 's' : ''}
              </span>
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .nm {
    max-width: 100%;
  }

  .nm-empty {
    padding: 32px;
    text-align: center;
  }

  .nm-empty-text {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }

  /* ── Grid layout: 2-col desktop, 1-col mobile ── */
  .nm-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(340px, 1fr));
    gap: 12px;
  }

  /* ── Frame card ── */
  .nm-card {
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    background: var(--bg-secondary);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    transition: border-color 0.15s;
  }

  .nm-card:hover {
    border-color: var(--glass-border-hover);
  }

  .nm-card-accent {
    height: 3px;
    background: var(--frame-accent);
  }

  .nm-card-body {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    flex: 1;
  }

  .nm-label {
    font-size: 0.95rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
    line-height: 1.3;
  }

  /* ── Sections ── */
  .nm-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .nm-section-label {
    font-size: 0.68rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
  }

  .nm-points {
    margin: 0;
    padding-left: 16px;
    font-size: 0.82rem;
    color: var(--text-secondary);
    line-height: 1.6;
  }

  .nm-points li + li {
    margin-top: 3px;
  }

  .nm-omissions {
    color: var(--text-tertiary);
  }

  .nm-omissions li::marker {
    color: var(--accent-warning);
  }

  /* ── Language pattern tags ── */
  .nm-tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .nm-tag {
    font-size: 0.7rem;
    padding: 3px 8px;
    border-radius: 4px;
    background: var(--bg-tertiary);
    color: var(--text-tertiary);
    font-style: italic;
  }

  /* ── Footer ── */
  .nm-footer {
    margin-top: auto;
    padding-top: 10px;
    border-top: 1px solid var(--glass-border);
    display: flex;
    align-items: center;
  }

  .nm-source-count {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 0.72rem;
    color: var(--text-muted);
  }

  /* ── Responsive: 1 col on mobile ── */
  @media (max-width: 768px) {
    .nm-grid {
      grid-template-columns: 1fr;
    }

    .nm-card-body {
      padding: 12px;
    }
  }
</style>
