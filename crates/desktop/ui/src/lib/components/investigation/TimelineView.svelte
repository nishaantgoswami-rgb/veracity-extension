<script lang="ts">
  import type { TimelineEvent, TimelineConflict } from '../../types/investigation';

  let { events, conflicts = [] }: {
    events: TimelineEvent[];
    conflicts?: TimelineConflict[];
  } = $props();

  // Merge conflicts from events' conflicting_dates with explicit conflicts prop
  let allConflicts: TimelineConflict[] = $derived.by(() => {
    const fromEvents: TimelineConflict[] = events
      .filter(e => e.conflicting_dates && e.conflicting_dates.length > 0)
      .map(e => ({
        event_description: e.description,
        dates_reported: [
          { date: e.date, source_url: e.source_urls[0] ?? '' },
          ...(e.conflicting_dates ?? []),
        ],
      }));
    // Deduplicate by description — prefer explicit conflicts
    const explicitDescs = new Set(conflicts.map(c => c.event_description));
    const merged = [
      ...conflicts,
      ...fromEvents.filter(c => !explicitDescs.has(c.event_description)),
    ];
    return merged;
  });

  function hasConflict(event: TimelineEvent): boolean {
    return (event.conflicting_dates?.length ?? 0) > 0;
  }

  function precisionClass(precision: string): string {
    return precision === 'approximate' || precision === 'month' || precision === 'year'
      ? 'approximate'
      : 'exact';
  }
</script>

<div class="tv">
  {#if events.length === 0}
    <div class="tv-empty">
      <p class="tv-empty-text">No timeline events found for this investigation.</p>
    </div>
  {:else}
    <!-- Conflict summary cards -->
    {#if allConflicts.length > 0}
      <div class="tv-conflicts-section">
        <span class="tv-conflicts-heading">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/>
            <line x1="12" y1="9" x2="12" y2="13"/>
            <line x1="12" y1="17" x2="12.01" y2="17"/>
          </svg>
          Date Conflicts ({allConflicts.length})
        </span>
        {#each allConflicts as conflict}
          <div class="tv-conflict-card">
            <p class="tv-conflict-desc">{conflict.event_description}</p>
            <div class="tv-conflict-dates">
              {#each conflict.dates_reported as dr}
                <span class="tv-conflict-date-chip">{dr.date}</span>
              {/each}
            </div>
            {#if conflict.note}
              <p class="tv-conflict-note">{conflict.note}</p>
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    <!-- Vertical timeline -->
    <div class="tv-timeline">
      {#each events as event, i}
        {@const isConflicting = hasConflict(event)}
        {@const precClass = precisionClass(event.date_precision)}
        <div
          class="tv-node"
          class:conflict={isConflicting}
          class:last={i === events.length - 1}
        >
          <!-- Center line + dot -->
          <div class="tv-line-col">
            <div class="tv-dot" class:conflict={isConflicting}></div>
            {#if i < events.length - 1}
              <div class="tv-connector" class:approximate={precClass === 'approximate'}></div>
            {/if}
          </div>

          <!-- Content -->
          <div class="tv-content" class:conflict={isConflicting}>
            <div class="tv-date-row">
              <span class="tv-date" class:approximate={precClass === 'approximate'}>
                {event.date}
              </span>
              {#if event.date_precision && event.date_precision !== 'approximate'}
                <span class="tv-precision">{event.date_precision}</span>
              {/if}
              {#if isConflicting}
                <span class="tv-conflict-badge">
                  <svg width="10" height="10" viewBox="0 0 24 24" fill="currentColor">
                    <path d="M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0z"/>
                  </svg>
                  Conflict
                </span>
              {/if}
            </div>

            <p class="tv-desc">{event.description}</p>

            <div class="tv-meta">
              <span class="tv-source-count">
                {event.source_urls.length} source{event.source_urls.length !== 1 ? 's' : ''}
              </span>
              {#if event.confidence && event.confidence !== 0.5}
                <span class="tv-confidence">
                  {Math.round(event.confidence * 100)}% confidence
                </span>
              {/if}
            </div>

            {#if event.source_urls.length > 0}
              <div class="tv-sources">
                {#each event.source_urls as url, si}
                  <a
                    href={url}
                    target="_blank"
                    rel="noopener"
                    class="tv-source-link"
                  >
                    source {si + 1}
                  </a>
                {/each}
              </div>
            {/if}

            {#if event.conflicting_dates && event.conflicting_dates.length > 0}
              <div class="tv-inline-conflicts">
                <span class="tv-inline-conflict-label">Conflicting dates reported:</span>
                {#each event.conflicting_dates as cd}
                  <span class="tv-inline-conflict-date">{cd.date}</span>
                  {#if cd.note}
                    <span class="tv-inline-conflict-note">({cd.note})</span>
                  {/if}
                {/each}
              </div>
            {/if}
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .tv {
    max-width: 100%;
  }

  .tv-empty {
    padding: 32px;
    text-align: center;
  }

  .tv-empty-text {
    font-size: 0.85rem;
    color: var(--text-muted);
    margin: 0;
  }

  /* ── Conflict summary cards ── */
  .tv-conflicts-section {
    margin-bottom: 24px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .tv-conflicts-heading {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--accent-danger);
    margin-bottom: 4px;
  }

  .tv-conflict-card {
    padding: 12px 14px;
    border: 1px solid color-mix(in srgb, var(--accent-danger) 30%, transparent);
    border-radius: 8px;
    background: color-mix(in srgb, var(--accent-danger) 6%, transparent);
  }

  .tv-conflict-desc {
    font-size: 0.85rem;
    color: var(--text-primary);
    margin: 0 0 8px;
    line-height: 1.5;
  }

  .tv-conflict-dates {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }

  .tv-conflict-date-chip {
    font-size: 0.72rem;
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 4px;
    background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
    color: var(--accent-danger);
  }

  .tv-conflict-note {
    font-size: 0.78rem;
    color: var(--text-tertiary);
    margin: 8px 0 0;
    font-style: italic;
  }

  /* ── Vertical timeline ── */
  .tv-timeline {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(400px, 1fr));
    gap: 8px;
  }

  .tv-node {
    display: flex;
    gap: 10px;
    position: relative;
  }

  /* ── Left column: line + dot ── */
  .tv-line-col {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 12px;
    flex-shrink: 0;
    position: relative;
  }

  .tv-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent-primary);
    border: 2px solid var(--bg-primary);
    box-shadow: 0 0 0 1.5px var(--accent-primary);
    flex-shrink: 0;
    z-index: 1;
    margin-top: 6px;
  }

  .tv-dot.conflict {
    background: var(--accent-danger);
    box-shadow: 0 0 0 1.5px var(--accent-danger);
  }

  .tv-connector {
    display: none;
  }

  /* ── Content card ── */
  .tv-content {
    flex: 1;
    padding: 10px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-secondary);
    transition: border-color 0.15s;
    min-width: 0;
  }

  .tv-content:hover {
    border-color: var(--glass-border-hover);
  }

  .tv-content.conflict {
    border-color: color-mix(in srgb, var(--accent-danger) 35%, transparent);
    background: color-mix(in srgb, var(--accent-danger) 4%, transparent);
  }

  .tv-date-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
    flex-wrap: wrap;
  }

  .tv-date {
    font-size: 0.85rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .tv-date.approximate {
    border-bottom: 1px dashed var(--text-muted);
  }

  .tv-precision {
    font-size: 0.6rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
    padding: 1px 5px;
    border-radius: 3px;
    background: var(--bg-tertiary);
  }

  .tv-conflict-badge {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 0.6rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--accent-danger) 15%, transparent);
    color: var(--accent-danger);
  }

  .tv-desc {
    font-size: 0.88rem;
    color: var(--text-secondary);
    line-height: 1.6;
    margin: 0 0 8px;
  }

  .tv-meta {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 6px;
  }

  .tv-source-count,
  .tv-confidence {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .tv-sources {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
    margin-top: 4px;
  }

  .tv-source-link {
    font-size: 0.68rem;
    color: var(--accent-primary);
    text-decoration: none;
    padding: 2px 6px;
    background: var(--glass-border);
    border-radius: 3px;
    transition: background 0.12s;
  }

  .tv-source-link:hover {
    background: var(--glass-border-hover);
  }

  /* ── Inline conflict dates ── */
  .tv-inline-conflicts {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
    margin-top: 8px;
    padding-top: 8px;
    border-top: 1px solid var(--glass-border);
    font-size: 0.72rem;
  }

  .tv-inline-conflict-label {
    color: var(--accent-danger);
    font-weight: 600;
  }

  .tv-inline-conflict-date {
    padding: 2px 6px;
    background: color-mix(in srgb, var(--accent-danger) 10%, transparent);
    border-radius: 3px;
    color: var(--accent-danger);
    font-weight: 600;
  }

  .tv-inline-conflict-note {
    color: var(--text-tertiary);
    font-style: italic;
  }

  /* ── Responsive ── */
  @media (max-width: 768px) {
    .tv-content {
      padding: 10px 12px;
    }

    .tv-node {
      gap: 12px;
    }

    .tv-desc {
      font-size: 0.82rem;
    }
  }
</style>
