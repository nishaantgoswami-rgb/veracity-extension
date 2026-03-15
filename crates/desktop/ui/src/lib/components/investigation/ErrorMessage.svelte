<script lang="ts">
  import type { ErrorMessage as ErrorMsg } from '../../types/inquiry';

  let { message, onRetry }: { message: ErrorMsg; onRetry?: () => void } = $props();
</script>

<div class="em-card">
  <div class="em-icon">
    <svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="10" />
      <line x1="12" y1="8" x2="12" y2="12" />
      <line x1="12" y1="16" x2="12.01" y2="16" />
    </svg>
  </div>
  <div class="em-body">
    <p class="em-text">{message.message}</p>
    {#if onRetry}
      <button class="em-retry" onclick={onRetry}>Retry</button>
    {/if}
  </div>
</div>

<style>
  .em-card {
    display: flex;
    align-items: flex-start;
    gap: 0.625rem;
    padding: 0.75rem 1rem;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-left: 3px solid var(--accent-danger);
    border-radius: 0.375rem;
    margin: 0.25rem 0;
  }

  .em-icon {
    flex-shrink: 0;
    color: var(--accent-danger);
    margin-top: 1px;
  }

  .em-body {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    min-width: 0;
  }

  .em-text {
    margin: 0;
    font-size: 0.875rem;
    color: var(--text-secondary);
    line-height: 1.4;
    word-break: break-word;
  }

  .em-retry {
    align-self: flex-start;
    padding: 0.25rem 0.625rem;
    font-size: 0.75rem;
    color: var(--text-primary);
    background: var(--bg-tertiary);
    border: 1px solid var(--glass-border);
    border-radius: 0.25rem;
    cursor: pointer;
    transition: border-color 0.15s ease;
  }

  .em-retry:hover {
    border-color: var(--accent-danger);
    color: var(--accent-danger);
  }
</style>
