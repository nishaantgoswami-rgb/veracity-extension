<script lang="ts">
  interface Props {
    /** True when TypeDB returned no data for this workspace */
    partialGraph: boolean;
    /** CDC lag in milliseconds; null means lag is unknown or zero */
    lagMs: number | null;
    /** True when TypeDB is fully unavailable (degraded_mode) */
    degraded?: boolean;
  }

  let { partialGraph, lagMs, degraded = false }: Props = $props();

  let variant = $derived(
    degraded ? 'danger' : partialGraph ? 'warning' : 'none'
  );

  let message = $derived.by(() => {
    if (degraded) {
      return 'Knowledge graph is offline. Relationship analysis and theory features are unavailable.';
    }
    if (partialGraph && lagMs !== null && lagMs > 5000) {
      return `Knowledge graph is syncing — entity relationships may not be complete. Lag: ${lagMs}ms.`;
    }
    if (partialGraph) {
      return 'Knowledge graph is syncing...';
    }
    return '';
  });
</script>

{#if variant !== 'none'}
  <div class="banner" class:danger={variant === 'danger'} class:warning={variant === 'warning'}>
    <span class="banner-dot"></span>
    <span class="banner-text">{message}</span>
  </div>
{/if}

<style>
  .banner {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    padding: 8px 12px;
    border-left: 3px solid var(--glass-border);
    font-size: 0.78rem;
    color: var(--text-secondary);
    background: var(--bg-secondary);
  }

  .banner.warning {
    border-left-color: var(--accent-warning);
    color: var(--accent-warning);
    background: rgba(227, 177, 91, 0.08);
  }

  .banner.danger {
    border-left-color: var(--accent-danger);
    color: var(--accent-danger);
    background: rgba(224, 109, 95, 0.08);
  }

  .banner-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex-shrink: 0;
    background: currentColor;
  }

  .banner-text {
    flex: 1;
    line-height: var(--line-height-tight);
  }
</style>
