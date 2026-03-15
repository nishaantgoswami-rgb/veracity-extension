<script lang="ts">
  import { marked } from 'marked';
  import type { InquiryChatMessage } from '../../types/inquiry';

  let { message }: { message: InquiryChatMessage } = $props();

  // Parse markdown to HTML
  let htmlContent = $derived(
    marked.parse(message.text, { async: false }) as string
  );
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
</style>
