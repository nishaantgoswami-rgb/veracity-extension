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

  marked.setOptions({ breaks: true, gfm: true });

  /** Extract hostname from URL, stripping www. */
  function extractDomain(url: string): string {
    try {
      return new URL(url).hostname.replace(/^www\./, '');
    } catch {
      return url;
    }
  }

  /** Replace [N] citation markers with clickable links to sources */
  function linkCitations(html: string, sources: typeof message.sources): string {
    if (!sources || sources.length === 0) return html;
    return html.replace(/\[(\d+)\]/g, (match, num) => {
      const idx = parseInt(num, 10) - 1;
      const source = sources[idx];
      if (!source) return match;
      const domain = extractDomain(source.url);
      return `<a href="${source.url}" target="_blank" rel="noopener noreferrer" class="icr-cite" data-source="${idx}" title="${source.title} — ${domain}">[${num}]</a>`;
    });
  }

  // Parse markdown then make citations interactive
  let htmlContent = $derived.by(() => {
    const raw = marked.parse(message.text, { async: false }) as string;
    return linkCitations(raw, message.sources);
  });

  let showEscalation = $derived(!message.isStreaming && message.text.length > 0);

  // Count how many sources are actually cited in the text
  let citedIndices = $derived.by(() => {
    const indices = new Set<number>();
    const matches = message.text.matchAll(/\[(\d+)\]/g);
    for (const m of matches) {
      indices.add(parseInt(m[1], 10) - 1);
    }
    return indices;
  });
</script>

<div class="icr" class:icr--streaming={message.isStreaming}>
  <div class="icr-content">
    {#if message.isStreaming && !message.text}
      <span class="icr-thinking">Searching and thinking<span class="icr-dots"></span></span>
    {:else}
      {@html htmlContent}
    {/if}
  </div>

  {#if message.sources && message.sources.length > 0 && !message.isStreaming}
    <div class="icr-sources">
      <div class="icr-sources-header">
        <span class="icr-sources-label">Sources</span>
        <span class="icr-sources-count">{message.sources.length}</span>
      </div>
      <div class="icr-sources-grid">
        {#each message.sources as source, i}
          <a
            href={source.url}
            target="_blank"
            rel="noopener noreferrer"
            class="icr-source-card"
            class:icr-source-card--cited={citedIndices.has(i)}
          >
            <div class="icr-source-card-top">
              <span class="icr-source-num">[{i + 1}]</span>
              <span class="icr-source-domain">{extractDomain(source.url)}</span>
            </div>
            <div class="icr-source-title">{source.title}</div>
            {#if source.snippet}
              <div class="icr-source-snippet">{source.snippet}</div>
            {/if}
          </a>
        {/each}
      </div>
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
    background: transparent;
    border: none;
    border-radius: 0;
    padding: 4px 0;
    max-width: 740px;
  }

  /* ── Content rendering ── */
  .icr-content {
    color: var(--text-secondary);
    font-family: var(--font-sans);
    font-size: var(--font-size-sm);
    line-height: 1.65;
    -webkit-font-smoothing: antialiased;
  }

  .icr-content :global(p) {
    margin: 0 0 16px;
  }

  .icr-content :global(p:last-child) {
    margin-bottom: 0;
  }

  /* Section headers — quiet labels, not shouts */
  .icr-content :global(h2) {
    font-size: var(--font-size-sm);
    font-weight: 600;
    text-transform: none;
    letter-spacing: 0;
    color: var(--text-primary);
    margin: 24px 0 8px;
    padding: 0;
    border-bottom: none;
  }

  .icr-content :global(h2:first-child) {
    margin-top: 0;
  }

  .icr-content :global(h3) {
    font-size: var(--font-size-sm);
    font-weight: 600;
    color: var(--text-primary);
    margin: 18px 0 6px;
  }

  .icr-content :global(a:not(.icr-cite)) {
    color: var(--accent-primary);
    text-decoration: none;
    border-bottom: 1px solid transparent;
    transition: border-color 0.15s;
  }

  .icr-content :global(a:not(.icr-cite):hover) {
    border-bottom-color: var(--accent-primary);
  }

  /* Inline citation pills */
  .icr-content :global(.icr-cite) {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 18px;
    height: 18px;
    font-size: 0.65em;
    font-weight: 600;
    text-decoration: none;
    padding: 0 4px;
    border-radius: 9px;
    background: var(--glass-border);
    color: var(--text-muted);
    transition: background 0.12s, color 0.12s;
    cursor: pointer;
    vertical-align: middle;
    line-height: 1;
    margin: 0 1px;
  }

  .icr-content :global(.icr-cite:hover) {
    background: var(--glass-border-hover);
    color: var(--text-primary);
  }

  .icr-content :global(ul),
  .icr-content :global(ol) {
    margin: 8px 0 16px;
    padding-left: 20px;
  }

  .icr-content :global(li) {
    margin: 0;
    padding: 3px 0;
    line-height: 1.6;
  }

  .icr-content :global(li + li) {
    margin-top: 4px;
  }

  .icr-content :global(strong) {
    font-weight: 600;
    color: var(--text-primary);
  }

  .icr-content :global(em) {
    font-style: italic;
  }

  /* ── Tables ── */
  .icr-content :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: 16px 0;
    font-size: 0.84em;
  }

  .icr-content :global(th) {
    text-align: left;
    font-weight: 600;
    color: var(--text-primary);
    padding: 8px 12px;
    border-bottom: 1px solid var(--glass-border-glow);
  }

  .icr-content :global(td) {
    padding: 8px 12px;
    border-bottom: 1px solid var(--glass-border-light);
    vertical-align: top;
  }

  .icr-content :global(tr:last-child td) {
    border-bottom: none;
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

  .icr-content :global(hr) {
    border: none;
    border-top: 1px solid var(--glass-border);
    margin: 16px 0;
  }

  /* ── Source cards ── */
  .icr-sources {
    margin-top: 20px;
    padding-top: 16px;
    border-top: 1px solid var(--glass-border-light);
  }

  .icr-sources-header {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 10px;
  }

  .icr-sources-label {
    font-size: 0.65rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .icr-sources-count {
    font-size: 0.6rem;
    font-weight: 600;
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 12%, transparent);
    border-radius: 10px;
    padding: 1px 6px;
  }

  .icr-sources-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
    gap: 8px;
  }

  .icr-source-card {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-tertiary);
    text-decoration: none;
    transition: border-color 0.15s, background 0.15s;
    overflow: hidden;
  }

  .icr-source-card:hover {
    border-color: color-mix(in srgb, var(--accent-primary) 40%, transparent);
    background: color-mix(in srgb, var(--accent-primary) 5%, var(--bg-tertiary));
  }

  .icr-source-card--cited {
    border-color: color-mix(in srgb, var(--accent-primary) 20%, transparent);
  }

  .icr-source-card-top {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .icr-source-num {
    font-size: 0.7rem;
    font-weight: 700;
    color: var(--accent-primary);
    flex-shrink: 0;
  }

  .icr-source-domain {
    font-size: 0.65rem;
    color: var(--text-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .icr-source-title {
    font-size: 0.78rem;
    color: var(--text-secondary);
    line-height: 1.35;
    line-clamp: 2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .icr-source-card:hover .icr-source-title {
    color: var(--text-primary);
  }

  .icr-source-snippet {
    font-size: 0.7rem;
    color: var(--text-muted);
    line-height: 1.35;
    line-clamp: 2;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  /* ── Thinking indicator ── */
  .icr-thinking {
    font-size: 0.85rem;
    color: var(--text-secondary);
    font-style: italic;
  }

  .icr-dots::after {
    content: '';
    animation: icr-dots 1.5s steps(4, end) infinite;
  }

  @keyframes icr-dots {
    0% { content: ''; }
    25% { content: '.'; }
    50% { content: '..'; }
    75% { content: '...'; }
  }

  /* ── Streaming state — smooth text reveal ── */
  .icr--streaming .icr-content {
    /* Mask fades the last ~40px of content to transparent,
       creating a soft reveal edge as new text streams in */
    mask-image: linear-gradient(to bottom, black calc(100% - 40px), transparent 100%);
    -webkit-mask-image: linear-gradient(to bottom, black calc(100% - 40px), transparent 100%);
  }

  /* Sources section slides in after streaming completes */
  .icr-sources {
    animation: icr-sources-in 0.5s cubic-bezier(0.22, 1, 0.36, 1);
  }

  @keyframes icr-sources-in {
    from { opacity: 0; transform: translateY(8px); }
    to { opacity: 1; transform: translateY(0); }
  }

  /* ── Streaming cursor ── */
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
    0%, 100% { opacity: 1; }
    50% { opacity: 0; }
  }

  /* ── Escalation buttons ── */
  .icr-escalation {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 16px;
    padding-top: 0;
    border-top: none;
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

  @media (max-width: 600px) {
    .icr-sources-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
