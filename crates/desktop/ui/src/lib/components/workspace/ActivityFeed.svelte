<script lang="ts">
  import type { ActivityItem } from '../api/researcher-engine';

  interface Props {
    activities: ActivityItem[];
  }

  let { activities }: Props = $props();

  function formatTime(ts: number): string {
    const date = new Date(ts * 1000);
    return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  }

  function getEventIcon(event: string): string {
    switch (event) {
      case 'cycle_start':
        return '🔄';
      case 'gaps_identified':
        return '🔍';
      case 'searches_planned':
        return '📋';
      case 'evidence_gathered':
        return '📚';
      case 'evaluation_complete':
        return '⚖️';
      case 'graph_updated':
        return '🕸️';
      case 'cycle_complete':
        return '✅';
      case 'cycle_error':
        return '❌';
      case 'engine_paused':
        return '⏸️';
      case 'engine_resumed':
        return '▶️';
      case 'engine_complete':
        return '🏁';
      case 'heartbeat':
        return '💓';
      default:
        return '📌';
    }
  }
</script>

<div class="activity-feed">
  <h3 class="feed-title">Activity</h3>
  <div class="feed-list">
    {#each activities.slice().reverse() as activity (activity.ts + '-' + activity.event)}
      <div class="feed-item" class:error={activity.event === 'cycle_error'}>
        <span class="feed-icon">{getEventIcon(activity.event)}</span>
        <span class="feed-time">{formatTime(activity.ts)}</span>
        <span class="feed-message">{activity.message}</span>
      </div>
    {/each}
    {#if activities.length === 0}
      <p class="feed-empty">Engine is starting up...</p>
    {/if}
  </div>
</div>

<style>
  .activity-feed {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--bg-secondary, #1a1a2e);
    border-radius: 8px;
    overflow: hidden;
  }

  .feed-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-primary, #eee);
    padding: 12px 16px 8px;
    margin: 0;
    border-bottom: 1px solid var(--glass-border, rgba(255,255,255,0.1));
  }

  .feed-list {
    flex: 1;
    overflow-y: auto;
    padding: 8px 0;
  }

  .feed-item {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 8px 16px;
    font-size: 13px;
    color: var(--text-secondary, #aaa);
    transition: background-color 0.2s;
  }

  .feed-item:hover {
    background: rgba(255, 255, 255, 0.05);
  }

  .feed-item.error {
    background: rgba(255, 0, 0, 0.1);
  }

  .feed-icon {
    flex-shrink: 0;
    font-size: 12px;
  }

  .feed-time {
    flex-shrink: 0;
    color: var(--text-muted, #666);
    font-family: monospace;
    font-size: 11px;
  }

  .feed-message {
    flex: 1;
    word-break: break-word;
  }

  .feed-empty {
    padding: 16px;
    text-align: center;
    color: var(--text-muted, #666);
    font-size: 13px;
    font-style: italic;
    margin: 0;
  }
</style>
