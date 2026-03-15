<script lang="ts">
  import type { Inquiry } from '../../types/inquiry';

  let { inquiries, activeInquiryId, onSelect, onNew, onDelete }: {
    inquiries: Inquiry[];
    activeInquiryId: string | null;
    onSelect: (id: string) => void;
    onNew: () => void;
    onDelete: (id: string) => void;
  } = $props();

  function formatTimeAgo(ts: number): string {
    const now = Date.now();
    const diff = Math.floor((now - ts) / 1000);
    if (diff < 60) return 'just now';
    if (diff < 3600) return `${Math.floor(diff / 60)}m`;
    if (diff < 86400) return `${Math.floor(diff / 3600)}h`;
    if (diff < 604800) return `${Math.floor(diff / 86400)}d`;
    return new Date(ts).toLocaleDateString(undefined, { month: 'short', day: 'numeric' });
  }

  function resultCount(inquiry: Inquiry): number {
    return inquiry.messages.filter(m => (m as any).role === 'assistant').length;
  }
</script>

<div class="ts-root">
  <div class="ts-header">
    <span class="ts-title">Investigations</span>
    <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
    <div class="ts-new-btn" onclick={onNew} title="New investigation">
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg">
        <path d="M8 2v12M2 8h12" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>
      </svg>
    </div>
  </div>

  <div class="ts-list">
    {#if inquiries.length === 0}
      <div class="ts-empty">
        <span>Start your first investigation</span>
      </div>
    {:else}
      {#each inquiries as inquiry (inquiry.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
        <div
          class="ts-item"
          class:ts-item--active={inquiry.id === activeInquiryId}
          onclick={() => onSelect(inquiry.id)}
        >
          <div class="ts-item-main">
            <div class="ts-item-title-row">
              {#if inquiry.activeInvestigationId !== null}
                <span class="ts-running-dot" title="Investigation running"></span>
              {/if}
              <span class="ts-item-title">{inquiry.title}</span>
            </div>
            <div class="ts-item-meta">
              <span class="ts-item-count">{resultCount(inquiry)} result{resultCount(inquiry) !== 1 ? 's' : ''}</span>
              <span class="ts-item-sep">·</span>
              <span class="ts-item-time">{formatTimeAgo(inquiry.updatedAt)}</span>
            </div>
          </div>
          <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
          <div
            class="ts-delete-btn"
            onclick={(e) => { e.stopPropagation(); onDelete(inquiry.id); }}
            title="Delete"
          >
            <svg width="12" height="12" viewBox="0 0 12 12" fill="none" xmlns="http://www.w3.org/2000/svg">
              <path d="M1 1l10 10M11 1L1 11" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
            </svg>
          </div>
        </div>
      {/each}
    {/if}
  </div>
</div>

<style>
  .ts-root {
    width: 240px;
    min-width: 240px;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--bg-secondary);
    border-right: 1px solid var(--glass-border);
    overflow: hidden;
  }

  .ts-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 12px 12px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
  }

  .ts-title {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-primary);
    letter-spacing: 0.02em;
  }

  .ts-new-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border-radius: 6px;
    color: var(--text-secondary);
    cursor: pointer;
    transition: background 0.15s ease, color 0.15s ease;
  }

  .ts-new-btn:hover {
    background: var(--bg-hover);
    color: var(--accent-primary);
  }

  .ts-list {
    flex: 1;
    overflow-y: auto;
    padding: 6px 0;
  }

  .ts-list::-webkit-scrollbar {
    width: 4px;
  }

  .ts-list::-webkit-scrollbar-track {
    background: transparent;
  }

  .ts-list::-webkit-scrollbar-thumb {
    background: var(--glass-border);
    border-radius: 2px;
  }

  .ts-empty {
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 32px 16px;
    text-align: center;
    color: var(--text-muted);
    font-size: 12px;
    line-height: 1.5;
  }

  .ts-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    margin: 0 4px;
    border-radius: 6px;
    cursor: pointer;
    transition: background 0.12s ease;
    border-left: 2px solid transparent;
  }

  .ts-item:hover {
    background: var(--bg-hover);
  }

  .ts-item:hover .ts-delete-btn {
    opacity: 1;
  }

  .ts-item--active {
    background: var(--bg-tertiary);
    border-left-color: var(--accent-primary);
  }

  .ts-item--active:hover {
    background: var(--bg-tertiary);
  }

  .ts-item-main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }

  .ts-item-title-row {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }

  .ts-item-title {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    flex: 1;
    min-width: 0;
  }

  .ts-running-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent-success);
    flex-shrink: 0;
    animation: ts-pulse 1.5s ease-in-out infinite;
  }

  @keyframes ts-pulse {
    0%, 100% { opacity: 1; transform: scale(1); }
    50% { opacity: 0.5; transform: scale(0.8); }
  }

  .ts-item-meta {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--text-muted);
  }

  .ts-item-count {
    color: var(--text-tertiary);
  }

  .ts-item-sep {
    color: var(--text-muted);
  }

  .ts-item-time {
    color: var(--text-muted);
  }

  .ts-delete-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 20px;
    height: 20px;
    border-radius: 4px;
    color: var(--text-muted);
    opacity: 0;
    flex-shrink: 0;
    transition: opacity 0.12s ease, background 0.12s ease, color 0.12s ease;
    cursor: pointer;
  }

  .ts-delete-btn:hover {
    background: var(--accent-danger);
    color: #fff;
    opacity: 1 !important;
  }
</style>
