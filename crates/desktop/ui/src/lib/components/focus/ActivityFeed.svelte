<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import type { EngineActivity } from '../../types/activity';

  interface Props {
    focusId: string;
    activities?: EngineActivity[];
    reviewCount?: number;
    onReviewItem?: (activityId: string) => void;
  }

  let {
    focusId,
    activities = $bindable([]),
    reviewCount = $bindable(0),
    onReviewItem,
  }: Props = $props();

  let filterKind = $state('all');
  let expandedIds = $state<Set<string>>(new Set());
  let pollInterval: ReturnType<typeof setInterval> | null = null;

  const KIND_FILTERS = ['all', 'cycle', 'gap', 'evidence', 'error'];

  function relativeTime(isoString: string): string {
    const now = Date.now();
    const then = new Date(isoString).getTime();
    const diffMs = now - then;
    const diffMin = Math.floor(diffMs / 60000);
    if (diffMin < 1) return 'just now';
    if (diffMin < 60) return `${diffMin}m ago`;
    const diffHr = Math.floor(diffMin / 60);
    if (diffHr < 24) return `${diffHr}h ago`;
    const diffDay = Math.floor(diffHr / 24);
    return `${diffDay}d ago`;
  }

  function getKindGroup(kind: string): string {
    if (kind.startsWith('cycle')) return 'cycle';
    if (kind === 'gaps_identified') return 'gap';
    if (kind === 'evidence_gathered') return 'evidence';
    if (kind === 'cycle_error') return 'error';
    return 'other';
  }

  let filteredActivities = $derived(
    filterKind === 'all'
      ? activities
      : activities.filter((a) => getKindGroup(a.kind) === filterKind)
  );

  function isError(kind: string): boolean {
    return kind === 'cycle_error';
  }

  function toggleExpand(id: string) {
    const next = new Set(expandedIds);
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    expandedIds = next;
  }

  function formatDetail(detail: Record<string, unknown>): { key: string; value: string }[] {
    return Object.entries(detail).map(([key, value]) => ({
      key,
      value: typeof value === 'object' ? JSON.stringify(value, null, 2) : String(value),
    }));
  }

  async function fetchActivities() {
    try {
      const res = await fetch(`/api/focuses/${focusId}/activity?limit=50`);
      if (res.ok) {
        const data = await res.json();
        activities = data.activities ?? [];
      }
    } catch {
      // Network error — keep existing data
    }
  }

  async function fetchReviewCount() {
    try {
      const res = await fetch(`/api/focuses/${focusId}/activity/review`);
      if (res.ok) {
        const data = await res.json();
        reviewCount = (data.items ?? []).length;
      }
    } catch {
      // Network error — keep existing count
    }
  }

  function handleReviewClick() {
    if (!onReviewItem) return;
    // Find oldest unreviewed item (last in newest-first list)
    const oldest = [...filteredActivities].at(-1);
    if (oldest) onReviewItem(oldest.id);
  }

  onMount(() => {
    fetchActivities();
    fetchReviewCount();
    pollInterval = setInterval(() => {
      fetchActivities();
      fetchReviewCount();
    }, 30000);
  });

  onDestroy(() => {
    if (pollInterval !== null) {
      clearInterval(pollInterval);
      pollInterval = null;
    }
  });
</script>

<div class="activity-feed">
  <!-- Header bar -->
  <div class="feed-header">
    <span class="feed-title">ACTIVITY</span>

    {#if reviewCount > 0}
      <button class="review-badge" onclick={handleReviewClick} title="Click to review oldest item">
        {reviewCount} need review
      </button>
    {/if}

    <div class="filter-group">
      {#each KIND_FILTERS as kind}
        <button
          class="filter-btn"
          class:active={filterKind === kind}
          onclick={() => (filterKind = kind)}
        >
          {kind.charAt(0).toUpperCase() + kind.slice(1)}
        </button>
      {/each}
    </div>
  </div>

  <!-- Feed list -->
  <div class="feed-list">
    {#each filteredActivities as activity (activity.id)}
      {@const expanded = expandedIds.has(activity.id)}
      {@const detail = formatDetail(activity.detail)}
      <div class="feed-item" class:error={isError(activity.kind)}>
        <div class="feed-row" onclick={() => detail.length > 0 && toggleExpand(activity.id)}>
          <!-- Kind icon -->
          <span class="feed-icon" aria-hidden="true">
            {#if activity.kind === 'cycle_start'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-primary)" stroke-width="1.5">
                <path d="M14 8A6 6 0 1 1 8 2" stroke-linecap="round"/>
                <polyline points="8,0 10,3 6,3" fill="var(--accent-primary)" stroke="none"/>
              </svg>
            {:else if activity.kind === 'cycle_complete'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-success)" stroke-width="1.5">
                <polyline points="3,8 6.5,12 13,4" stroke-linecap="round" stroke-linejoin="round"/>
              </svg>
            {:else if activity.kind === 'cycle_error'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-danger)" stroke-width="1.5">
                <circle cx="8" cy="8" r="6"/>
                <line x1="5.5" y1="5.5" x2="10.5" y2="10.5" stroke-linecap="round"/>
                <line x1="10.5" y1="5.5" x2="5.5" y2="10.5" stroke-linecap="round"/>
              </svg>
            {:else if activity.kind === 'gaps_identified'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-warning)" stroke-width="1.5">
                <circle cx="7" cy="7" r="4.5"/>
                <line x1="10.5" y1="10.5" x2="14" y2="14" stroke-linecap="round"/>
              </svg>
            {:else if activity.kind === 'evidence_gathered'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-primary)" stroke-width="1.5">
                <rect x="3" y="2" width="10" height="12" rx="1"/>
                <line x1="5.5" y1="5.5" x2="10.5" y2="5.5" stroke-linecap="round"/>
                <line x1="5.5" y1="8" x2="10.5" y2="8" stroke-linecap="round"/>
                <line x1="5.5" y1="10.5" x2="8" y2="10.5" stroke-linecap="round"/>
              </svg>
            {:else if activity.kind === 'evaluation_complete'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-primary)" stroke-width="1.5">
                <line x1="8" y1="2" x2="8" y2="13" stroke-linecap="round"/>
                <line x1="3" y1="6" x2="13" y2="6" stroke-linecap="round"/>
                <path d="M4.5 6 L3 10" stroke-linecap="round"/>
                <path d="M11.5 6 L13 10" stroke-linecap="round"/>
                <path d="M2 10 L6 10" stroke-linecap="round"/>
                <path d="M10 10 L14 10" stroke-linecap="round"/>
              </svg>
            {:else if activity.kind === 'graph_updated'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-primary)" stroke-width="1.5">
                <circle cx="8" cy="8" r="2"/>
                <circle cx="3" cy="4" r="1.5"/>
                <circle cx="13" cy="4" r="1.5"/>
                <circle cx="3" cy="12" r="1.5"/>
                <circle cx="13" cy="12" r="1.5"/>
                <line x1="5" y1="7" x2="4.5" y2="5.5"/>
                <line x1="11" y1="7" x2="11.5" y2="5.5"/>
                <line x1="5" y1="9" x2="4.5" y2="10.5"/>
                <line x1="11" y1="9" x2="11.5" y2="10.5"/>
              </svg>
            {:else if activity.kind === 'engine_paused'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--accent-warning)" stroke-width="1.5">
                <rect x="4" y="3" width="3" height="10" rx="1"/>
                <rect x="9" y="3" width="3" height="10" rx="1"/>
              </svg>
            {:else if activity.kind === 'engine_complete'}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--text-muted)" stroke-width="1.5">
                <path d="M3 13 L8 3 L13 13" stroke-linecap="round" stroke-linejoin="round"/>
                <line x1="5" y1="10" x2="11" y2="10" stroke-linecap="round"/>
              </svg>
            {:else}
              <svg viewBox="0 0 16 16" fill="none" stroke="var(--text-muted)" stroke-width="1.5">
                <circle cx="8" cy="5" r="2"/>
                <line x1="8" y1="7" x2="8" y2="14" stroke-linecap="round"/>
              </svg>
            {/if}
          </span>

          <span class="feed-time">{relativeTime(activity.created_at)}</span>
          <span class="feed-message">{activity.message}</span>

          {#if detail.length > 0}
            <span class="expand-toggle" aria-label={expanded ? 'Collapse' : 'Expand'}>
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" class:rotated={expanded}>
                <polyline points="4,6 8,10 12,6" stroke-linecap="round" stroke-linejoin="round"/>
              </svg>
            </span>
          {/if}
        </div>

        {#if expanded && detail.length > 0}
          <div class="feed-detail">
            {#each detail as { key, value }}
              <div class="detail-row">
                <span class="detail-key">{key}</span>
                <span class="detail-value">{value}</span>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/each}

    {#if filteredActivities.length === 0}
      <p class="feed-empty">
        {filterKind === 'all' ? 'No activity yet.' : `No ${filterKind} events.`}
      </p>
    {/if}
  </div>
</div>

<style>
  .activity-feed {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    overflow: hidden;
  }

  /* ── Header ── */
  .feed-header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
    flex-wrap: wrap;
  }

  .feed-title {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .review-badge {
    background: color-mix(in srgb, var(--accent-warning) 15%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-warning) 40%, transparent);
    color: var(--accent-warning);
    font-size: 11px;
    font-weight: 600;
    padding: 2px 9px;
    border-radius: 999px;
    cursor: pointer;
    transition: background 0.15s;
    white-space: nowrap;
  }

  .review-badge:hover {
    background: color-mix(in srgb, var(--accent-warning) 25%, transparent);
  }

  .filter-group {
    display: flex;
    gap: 4px;
    margin-left: auto;
  }

  .filter-btn {
    font-size: 11px;
    padding: 2px 8px;
    border-radius: 4px;
    border: 1px solid var(--glass-border);
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    transition: background 0.15s, color 0.15s, border-color 0.15s;
  }

  .filter-btn:hover {
    background: var(--glass-border-light);
    color: var(--text-secondary);
  }

  .filter-btn.active {
    background: var(--glass-border);
    color: var(--text-primary);
    border-color: var(--glass-border-hover);
  }

  /* ── Feed list ── */
  .feed-list {
    flex: 1;
    overflow-y: auto;
    padding: 4px 0;
    scroll-behavior: smooth;
  }

  .feed-item {
    border-bottom: 1px solid var(--glass-border-light);
    transition: background 0.15s;
  }

  .feed-item:hover {
    background: var(--glass-border-light);
  }

  .feed-item.error {
    background: color-mix(in srgb, var(--accent-danger) 7%, transparent);
  }

  .feed-item.error:hover {
    background: color-mix(in srgb, var(--accent-danger) 12%, transparent);
  }

  /* ── Feed row ── */
  .feed-row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    cursor: default;
  }

  .feed-icon {
    flex-shrink: 0;
    width: 16px;
    height: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .feed-icon svg {
    width: 14px;
    height: 14px;
  }

  .feed-time {
    flex-shrink: 0;
    font-size: 10px;
    font-family: monospace;
    color: var(--text-muted);
    min-width: 52px;
  }

  .feed-message {
    flex: 1;
    font-size: 12px;
    color: var(--text-secondary);
    word-break: break-word;
  }

  .expand-toggle {
    flex-shrink: 0;
    color: var(--text-muted);
    cursor: pointer;
    display: flex;
    align-items: center;
  }

  .expand-toggle svg {
    width: 12px;
    height: 12px;
    transition: transform 0.2s;
  }

  .expand-toggle svg.rotated {
    transform: rotate(180deg);
  }

  /* ── Detail panel ── */
  .feed-detail {
    padding: 6px 14px 10px 38px;
    display: flex;
    flex-direction: column;
    gap: 3px;
    background: var(--glass-bg-dark);
  }

  .detail-row {
    display: flex;
    gap: 8px;
    font-size: 11px;
  }

  .detail-key {
    flex-shrink: 0;
    color: var(--text-muted);
    font-family: monospace;
    min-width: 80px;
    text-align: right;
  }

  .detail-value {
    color: var(--text-secondary);
    font-family: monospace;
    word-break: break-all;
    white-space: pre-wrap;
  }

  /* ── Empty state ── */
  .feed-empty {
    padding: 24px 16px;
    text-align: center;
    color: var(--text-muted);
    font-size: 12px;
    font-style: italic;
    margin: 0;
  }

  /* ── Scrollbar ── */
  .feed-list::-webkit-scrollbar {
    width: 4px;
  }

  .feed-list::-webkit-scrollbar-track {
    background: transparent;
  }

  .feed-list::-webkit-scrollbar-thumb {
    background: var(--glass-border);
    border-radius: 2px;
  }

  .feed-list::-webkit-scrollbar-thumb:hover {
    background: var(--glass-border-hover);
  }
</style>
