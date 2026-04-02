<script lang="ts">
  import type { InvestigationSource, InvestigationSourceType } from '../../types/investigation';

  let { sources }: { sources: InvestigationSource[] } = $props();

  // Group sources by type
  let groupedSources = $derived(
    sources.reduce<Record<string, InvestigationSource[]>>((acc, source) => {
      const type = source.source_type;
      if (!acc[type]) acc[type] = [];
      acc[type].push(source);
      return acc;
    }, {})
  );

  // Sorted group keys: primary_document first, then alphabetical
  let groupKeys = $derived(
    Object.keys(groupedSources).sort((a, b) => {
      if (a === 'primary_document') return -1;
      if (b === 'primary_document') return 1;
      return a.localeCompare(b);
    })
  );

  // Display labels for source types
  const TYPE_LABELS: Record<InvestigationSourceType, string> = {
    government: 'Government',
    academic: 'Academic',
    news: 'News',
    blog: 'Blog',
    social_media: 'Social Media',
    press_release: 'Press Release',
    legal: 'Legal',
    data_repository: 'Data Repository',
    primary_document: 'Primary Document',
    other: 'Other',
  };

  // Icon colors per source type
  const TYPE_COLORS: Record<InvestigationSourceType, string> = {
    government: 'var(--source-government)',
    academic: 'var(--source-independent)',
    news: 'var(--source-msm)',
    blog: 'var(--source-substack)',
    social_media: 'var(--accent-danger)',
    press_release: 'var(--accent-warning)',
    legal: 'var(--source-government)',
    data_repository: 'var(--accent-success)',
    primary_document: 'var(--provenance-high)',
    other: 'var(--text-muted)',
  };

  function formatUrl(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, '');
    } catch {
      return url;
    }
  }
</script>

<div class="eb">
  {#if sources.length === 0}
    <div class="eb-empty">
      <p class="eb-empty-text">No sources found for this investigation.</p>
    </div>
  {:else}
    {#each groupKeys as groupType}
      {@const groupSources = groupedSources[groupType]}
      {@const typeColor = TYPE_COLORS[groupType as InvestigationSourceType] ?? 'var(--text-muted)'}
      <div class="eb-group">
        <div class="eb-group-header">
          <span class="eb-group-dot" style="background: {typeColor}"></span>
          <span class="eb-group-label">
            {TYPE_LABELS[groupType as InvestigationSourceType] ?? groupType}
          </span>
          <span class="eb-group-count">{groupSources.length}</span>
        </div>

        <div class="eb-group-cards">
          {#each groupSources as source}
            <a
              href={source.url}
              target="_blank"
              rel="noopener"
              class="eb-card"
              class:primary={source.is_primary}
            >
              <div class="eb-card-top">
                <span class="eb-card-title">{source.title}</span>
                {#if source.is_primary}
                  <span class="eb-primary-badge">Primary</span>
                {/if}
              </div>
              <span class="eb-card-url">{formatUrl(source.url)}</span>
              <div class="eb-card-meta">
                <span
                  class="eb-card-type"
                  style="color: {typeColor}"
                >
                  {TYPE_LABELS[source.source_type] ?? source.source_type}
                </span>
                {#if source.published_date}
                  <span class="eb-card-date">{source.published_date}</span>
                {/if}
                {#if source.author}
                  <span class="eb-card-author">{source.author}</span>
                {/if}
              </div>
            </a>
          {/each}
        </div>
      </div>
    {/each}
  {/if}
</div>

<style>
  .eb {
    max-width: 100%;
  }

  .eb-empty {
    padding: 32px;
    text-align: center;
  }

  .eb-empty-text {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }

  /* ── Group ── */
  .eb-group {
    margin-bottom: 24px;
  }

  .eb-group:last-child {
    margin-bottom: 0;
  }

  .eb-group-header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
  }

  .eb-group-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .eb-group-label {
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-secondary);
  }

  .eb-group-count {
    font-size: 0.65rem;
    font-weight: 700;
    color: var(--text-muted);
    min-width: 18px;
    height: 18px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 9px;
    background: var(--glass-border);
  }

  /* ── Source cards ── */
  .eb-group-cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
    gap: 8px;
  }

  .eb-card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 14px 16px;
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    background: var(--bg-secondary);
    text-decoration: none;
    transition: all 0.15s;
  }

  .eb-card:hover {
    border-color: var(--glass-border-hover);
    background: var(--bg-hover);
  }

  .eb-card.primary {
    border-left: 3px solid var(--provenance-high);
    background: color-mix(in srgb, var(--provenance-high) 4%, transparent);
  }

  .eb-card.primary:hover {
    background: color-mix(in srgb, var(--provenance-high) 8%, transparent);
  }

  .eb-card-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
  }

  .eb-card-title {
    font-size: 0.85rem;
    color: var(--text-primary);
    line-height: 1.4;
    overflow: hidden;
    text-overflow: ellipsis;
    line-clamp: 2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .eb-primary-badge {
    font-size: 0.6rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 2px 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--provenance-high) 15%, transparent);
    color: var(--provenance-high);
    flex-shrink: 0;
    white-space: nowrap;
  }

  .eb-card-url {
    font-size: 0.72rem;
    color: var(--accent-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .eb-card-meta {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }

  .eb-card-type {
    font-size: 0.65rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .eb-card-date {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .eb-card-author {
    font-size: 0.7rem;
    color: var(--text-tertiary);
  }

  /* ── Responsive ── */
  @media (max-width: 768px) {
    .eb-card {
      padding: 12px;
    }

    .eb-card-title {
      font-size: 0.8rem;
    }
  }
</style>
