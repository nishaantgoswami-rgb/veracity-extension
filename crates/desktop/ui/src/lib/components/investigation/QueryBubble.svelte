<script lang="ts">
  import type { QueryMessage } from '../../types/inquiry';

  let { message }: { message: QueryMessage } = $props();

  const depthLabel: Record<string, string> = {
    quick_check: 'Quick',
    investigation: 'Standard',
    deep: 'Deep',
  };

  const depth = $derived(message.depth ?? 'quick_check');

  function relativeTime(ts: number): string {
    const diff = Math.floor((Date.now() - ts) / 1000);
    if (diff < 60) return 'just now';
    if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
    if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
    return `${Math.floor(diff / 86400)}d ago`;
  }
</script>

<div class="qb-wrapper">
  <div class="qb-bubble">
    <p class="qb-text">{message.query}</p>
    <div class="qb-meta">
      <span class="qb-depth qb-depth--{depth}">
        {depthLabel[depth] ?? depth}
      </span>
      <span class="qb-time">{relativeTime(message.ts)}</span>
    </div>
  </div>
</div>

<style>
  .qb-wrapper {
    display: flex;
    justify-content: flex-end;
    padding: 2px 0;
  }

  .qb-bubble {
    max-width: 72%;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 1rem 1rem 0.25rem 1rem;
    padding: 0.625rem 0.875rem 0.5rem;
    display: flex;
    flex-direction: column;
    gap: 0.375rem;
  }

  .qb-text {
    margin: 0;
    font-size: 0.875rem;
    line-height: 1.5;
    color: var(--text-primary);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .qb-meta {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    justify-content: flex-end;
  }

  .qb-depth {
    font-size: 0.675rem;
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    padding: 0.125rem 0.4rem;
    border-radius: 0.25rem;
    border: 1px solid transparent;
  }

  .qb-depth--quick_check {
    color: var(--accent-success);
    border-color: var(--accent-success);
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
  }

  .qb-depth--investigation {
    color: var(--accent-primary);
    border-color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 12%, transparent);
  }

  .qb-depth--deep {
    color: var(--accent-warning);
    border-color: var(--accent-warning);
    background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
  }

  .qb-time {
    font-size: 0.675rem;
    color: var(--text-muted);
  }
</style>
