<script lang="ts">
  import { marked } from 'marked';
  import type { InquiryChatMessage } from '../../types/inquiry';

  let { 
    message,
    onResearchThis,
    onInvestigateThis,
    onViewWorkspace,
  }: { 
    message: InquiryChatMessage;
    onResearchThis?: () => void;
    onInvestigateThis?: () => void;
    onViewWorkspace?: () => void;
  } = $props();

  // Parse markdown to HTML
  let htmlContent = $derived(
    marked.parse(message.text, { async: false }) as string
  );

  // Only show escalation buttons when the message is complete (not streaming)
  // and there's actual content
  let showEscalation = $derived(!message.isStreaming && message.text.length > 0);
</script>

<div class="icr">
  <div class="icr-content">
    {@html htmlContent}
  </div>

  {#if message.sources && message.sources.length > 0}
    <div class="icr-sources">
      <div class="icr-sources-label">Sources</div>
      <ul class="icr-sources-list">
        {#each message.sources as source, i}
          <li class="icr-source-item">
            <span class="icr-source-num">[{i + 1}]</span>
            <a
              href={source.url}
              target="_blank"
              rel="noopener noreferrer"
              class="icr-source-link"
            >
              {source.title}
            </a>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  <!-- Escalation buttons -->
  {#if showEscalation}
    <div class="icr-escalation">
      <span class="icr-escalation-label">Go deeper</span>
      {#if onViewWorkspace}
        <button class="icr-escalation-btn icr-escalation-btn--view" onclick={onViewWorkspace}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/>
            <circle cx="12" cy="12" r="3"/>
          </svg>
          View workspace
        </button>
      {:else}
        <button class="icr-escalation-btn icr-escalation-btn--research" onclick={onResearchThis}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M9 3h6v2H9zM10 5v6l-3 7h10l-3-7V5"/>
            <path d="M9 3l1 2h4l1-2"/>
          </svg>
          Research this
        </button>
        <button class="icr-escalation-btn icr-escalation-btn--investigate" onclick={onInvestigateThis}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="11" cy="11" r="9"/>
            <path d="M21 21l-4.35-4.35"/>
            <circle cx="11" cy="8" r="1.5" fill="currentColor"/>
            <circle cx="8" cy="14" r="1.5" fill="currentColor"/>
            <circle cx="14" cy="14" r="1.5" fill="currentColor"/>
          </svg>
          Investigate this
        </button>
      {/if}
    </div>
  {/if}

  {#if message.isStreaming}
    <span class="icr-cursor"></span>
  {/if}
</div>

<style>
  .icr {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    padding: 16px 20px;
    max-width: 720px;
  }

  .icr-content {
    color: var(--text-primary);
    font-size: 0.92rem;
    line-height: 1.65;
  }

  .icr-content :global(p) {
    margin: 0 0 12px;
  }

  .icr-content :global(p:last-child) {
    margin-bottom: 0;
  }

  .icr-content :global(a) {
    color: var(--accent-primary);
    text-decoration: none;
    border-bottom: 1px solid transparent;
    transition: border-color 0.15s;
  }

  .icr-content :global(a:hover) {
    border-bottom-color: var(--accent-primary);
  }

  .icr-content :global(ul),
  .icr-content :global(ol) {
    margin: 8px 0;
    padding-left: 20px;
  }

  .icr-content :global(li) {
    margin: 4px 0;
  }

  .icr-content :global(strong) {
    font-weight: 600;
    color: var(--text-primary);
  }

  .icr-content :global(em) {
    font-style: italic;
    color: var(--text-secondary);
  }

  .icr-content :global(code) {
    background: var(--bg-tertiary);
    border-radius: 4px;
    padding: 2px 6px;
    font-family: var(--font-mono, monospace);
    font-size: 0.85em;
  }

  .icr-content :global(pre) {
    background: var(--bg-tertiary);
    border-radius: 8px;
    padding: 12px 16px;
    overflow-x: auto;
    margin: 12px 0;
  }

  .icr-content :global(pre code) {
    background: none;
    padding: 0;
  }

  .icr-content :global(blockquote) {
    border-left: 3px solid var(--accent-primary);
    margin: 12px 0;
    padding-left: 16px;
    color: var(--text-secondary);
    font-style: italic;
  }

  .icr-sources {
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--glass-border);
  }

  .icr-sources-label {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    margin-bottom: 8px;
  }

  .icr-sources-list {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .icr-source-item {
    display: flex;
    align-items: baseline;
    gap: 6px;
    margin: 4px 0;
    font-size: 0.78rem;
  }

  .icr-source-num {
    color: var(--accent-primary);
    font-weight: 600;
    flex-shrink: 0;
  }

  .icr-source-link {
    color: var(--text-secondary);
    text-decoration: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    transition: color 0.15s;
  }

  .icr-source-link:hover {
    color: var(--accent-primary);
  }

  .icr-cursor {
    display: inline-block;
    width: 2px;
    height: 1em;
    background: var(--accent-primary);
    margin-left: 2px;
    animation: icr-blink 1s step-end infinite;
    vertical-align: text-bottom;
  }

  @keyframes icr-blink {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0;
    }
  }

  /* ═══════════════════════════════════
     ESCALATION BUTTONS
     ═══════════════════════════════════ */
  .icr-escalation {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--glass-border);
    flex-wrap: wrap;
  }

  .icr-escalation-label {
    font-size: 11px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin-right: 4px;
  }

  .icr-escalation-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 14px;
    font-size: 12px;
    font-weight: 500;
    border-radius: 6px;
    border: 1px solid var(--glass-border);
    background: var(--bg-tertiary);
    color: var(--text-primary);
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .icr-escalation-btn:hover {
    border-color: var(--accent-primary);
  }

  .icr-escalation-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .icr-escalation-btn--research:hover {
    background: color-mix(in srgb, var(--accent-primary) 12%, transparent);
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .icr-escalation-btn--investigate:hover {
    background: color-mix(in srgb, var(--accent-warning) 12%, transparent);
    border-color: var(--accent-warning);
    color: var(--accent-warning);
  }

  .icr-escalation-btn--view:hover {
    background: color-mix(in srgb, var(--accent-success) 12%, transparent);
    border-color: var(--accent-success);
    color: var(--accent-success);
  }

  .icr-escalation-btn svg {
    width: 14px;
    height: 14px;
    flex-shrink: 0;
  }
</style>
